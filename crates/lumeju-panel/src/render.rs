//! Disegno con egui su una superficie wgpu collegata al wl_surface del layer.

use std::ptr::NonNull;

use lumeju_common::config::PanelConfig;

use crate::bar::{self, ClockText, WindowView};
use crate::icons::IconLoader;
use crate::layout::{self, Target};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
};
use smithay_client_toolkit::reexports::client::{protocol::wl_surface, Connection, Proxy};

/// Involucro che permette a wgpu di conoscere il wl_display già all'istanza.
#[derive(Debug)]
struct WaylandDisplay(RawDisplayHandle);
// SAFETY: contiene solo un puntatore opaco a wl_display, usato da wgpu senza mutarlo.
unsafe impl Send for WaylandDisplay {}
unsafe impl Sync for WaylandDisplay {}
impl raw_window_handle::HasDisplayHandle for WaylandDisplay {
    fn display_handle(
        &self,
    ) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
        // SAFETY: il wl_display vive quanto la connessione, più a lungo del Renderer.
        Ok(unsafe { raw_window_handle::DisplayHandle::borrow_raw(self.0) })
    }
}

pub struct Renderer {
    cfg: PanelConfig,
    ctx: egui::Context,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    alpha_mode: wgpu::CompositeAlphaMode,
    present_mode: wgpu::PresentMode,
    egui_renderer: egui_wgpu::Renderer,
    icons: IconLoader,
}

impl Renderer {
    pub fn new(conn: &Connection, wl_surface: &wl_surface::WlSurface, cfg: PanelConfig) -> Self {
        let raw_display_handle = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(
            NonNull::new(conn.backend().display_ptr() as *mut _).expect("wl_display nullo"),
        ));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(
            Box::new(WaylandDisplay(raw_display_handle)),
        ));
        let raw_window_handle = RawWindowHandle::Wayland(WaylandWindowHandle::new(
            NonNull::new(wl_surface.id().as_ptr() as *mut _).expect("wl_surface nullo"),
        ));

        // SAFETY: display e surface restano validi finché vive Renderer
        // (main distrugge Renderer prima del layer surface).
        let surface = unsafe {
            instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: Some(raw_display_handle),
                    raw_window_handle,
                })
                .expect("impossibile creare la superficie wgpu")
        };

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .expect("nessuna scheda grafica (nemmeno software) adatta");

        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .expect("impossibile aprire il dispositivo grafico");

        let caps = surface.get_capabilities(&adapter);
        // Preferisce un formato non-sRGB: i colori #rrggbb restano esattamente quelli scritti.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let alpha_mode = if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            wgpu::CompositeAlphaMode::Auto
        };
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };

        let egui_renderer =
            egui_wgpu::Renderer::new(&device, format, egui_wgpu::RendererOptions::default());

        let ctx = egui::Context::default();
        // Niente animazioni: tutti i cambi di stato sono immediati.
        ctx.global_style_mut(|s| s.animation_time = 0.0);

        let icons = IconLoader::new(&cfg.icons);

        Renderer {
            icons,
            cfg,
            ctx,
            surface,
            device,
            queue,
            format,
            alpha_mode,
            present_mode,
            egui_renderer,
        }
    }

    /// Disegna un fotogramma. `width`/`height` in pixel logici, `scale` intera.
    pub fn draw(&mut self, width: u32, height: u32, scale: f32, windows: &[WindowView], hover: Option<Target>) {
        let px_w = (width as f32 * scale) as u32;
        let px_h = (height as f32 * scale) as u32;
        if px_w == 0 || px_h == 0 {
            return;
        }

        self.surface.configure(
            &self.device,
            &wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: self.format,
                width: px_w,
                height: px_h,
                present_mode: self.present_mode,
                desired_maximum_frame_latency: 2,
                alpha_mode: self.alpha_mode,
                view_formats: vec![],
                color_space: Default::default(),
            },
        );

        // --- egui ---
        self.ctx.set_pixels_per_point(scale);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width as f32, height as f32),
            )),
            ..Default::default()
        };
        let now = chrono::Local::now();
        let clock = ClockText { time: now.format("%H:%M").to_string(), date: now.format("%d/%m/%y").to_string() };
        let lay = layout::compute(&self.cfg, width as f32, height as f32, windows.len());
        let (cfg, icons) = (&self.cfg, &mut self.icons);
        let output = self.ctx.run_ui(raw, |ui| bar::draw(ui, cfg, &lay, windows, icons, hover, &clock, scale));
        let paint_jobs = self.ctx.tessellate(output.shapes, output.pixels_per_point);

        // egui pretende che le "textures_delta" vengano consumate (anche se
        // il fotogramma poi non si disegna): le prendiamo subito.
        let mut textures_delta = output.textures_delta;
        for (id, deltas) in std::mem::take(&mut textures_delta.set) {
            for delta in &deltas {
                self.egui_renderer.update_texture(&self.device, &self.queue, id, delta);
            }
        }

        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [px_w, px_h],
            pixels_per_point: scale,
        };

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            other => {
                eprintln!("lumeju-panel: fotogramma non disponibile: {other:?}");
                for id in &textures_delta.free {
                    self.egui_renderer.free_texture(id);
                }
                return;
            }
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self.device.create_command_encoder(&Default::default());
        let extra = self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &screen,
        );

        let bg = self.cfg.colors.bar_bg;
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("lumeju-panel"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: bg.0 as f64 / 255.0,
                                g: bg.1 as f64 / 255.0,
                                b: bg.2 as f64 / 255.0,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            self.egui_renderer.render(&mut pass, &paint_jobs, &screen);
        }

        self.queue
            .submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
        self.queue.present(frame);

        for id in &textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
    }
}
