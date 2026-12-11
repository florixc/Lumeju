//! lumeju-panel v0.2: barra in basso (wlr-layer-shell) disegnata con egui su wgpu.
//! Mostra le finestre aperte (un pulsante ciascuna, senza raggruppamento),
//! l'orologio, le icone di Start e Mostra desktop; il clic su un pulsante
//! porta in primo piano o riduce a icona la finestra.

mod bar;
mod icons;
mod layout;
mod render;
mod toplevels;

use std::num::NonZeroU32;
use std::time::Duration;

use bar::WindowView;
use chrono::Timelike;
use egui::Pos2;
use layout::Target;
use lumeju_common::config::{self, PanelConfig};
use render::Renderer;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        calloop_wayland_source::WaylandSource,
        client::{
            globals::registry_queue_init,
            protocol::{wl_output, wl_pointer, wl_seat, wl_surface},
            Connection, QueueHandle,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        pointer::{PointerEvent, PointerEventKind, PointerHandler, BTN_LEFT},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
};
use toplevels::Window;
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1;

/// Tempo fino all'inizio del prossimo minuto (per aggiornare l'orologio).
fn until_next_minute() -> Duration {
    let secs = 60 - chrono::Local::now().second().min(59);
    Duration::from_secs(secs as u64).max(Duration::from_secs(1))
}

fn main() {
    let cfg = config::load_panel();
    let height = cfg.panel.height;

    let conn = Connection::connect_to_env().expect("impossibile collegarsi a Wayland");
    let (globals, event_queue) = registry_queue_init(&conn).expect("registro Wayland");
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh).expect("manca wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh)
        .expect("il compositor non offre wlr-layer-shell (serve labwc o simile)");

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Top, Some("lumeju-panel"), None);
    layer.set_anchor(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    // Larghezza 0 = tutta quella disponibile; altezza fissa in pixel logici.
    layer.set_size(0, height);
    layer.set_exclusive_zone(height as i32);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.commit();

    let renderer = Renderer::new(&conn, layer.wl_surface(), cfg.clone());

    // Elenco finestre (wlr-foreign-toplevel-management). Se il compositor non
    // lo offre la barra parte lo stesso, ma senza finestre.
    let toplevel_manager = globals
        .bind::<ZwlrForeignToplevelManagerV1, _, _>(&qh, 1..=3, ())
        .map_err(|e| eprintln!("lumeju-panel: niente wlr-foreign-toplevel-management: {e}"))
        .ok();

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        seat_state: SeatState::new(&globals, &qh),
        cfg,
        layer,
        renderer,
        width: 1,
        height,
        scale: 1,
        configured: false,
        exit: false,
        windows: Vec::new(),
        _toplevel_manager: toplevel_manager,
        seat: None,
        pointer: None,
        pointer_pos: None,
        hover: None,
    };

    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("ciclo di eventi");
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue)
        .insert(handle.clone())
        .expect("sorgente Wayland");
    // Orologio: ridisegna all'inizio di ogni minuto, mai di più.
    handle
        .insert_source(Timer::from_duration(until_next_minute()), |_, _, app| {
            app.redraw();
            TimeoutAction::ToDuration(until_next_minute())
        })
        .expect("timer dell'orologio");

    while !app.exit {
        event_loop.dispatch(None, &mut app).expect("errore nel ciclo di eventi");
    }
    // La superficie wgpu va distrutta prima del layer surface.
    drop(app.renderer);
    drop(app.layer);
}

struct App {
    registry_state: RegistryState,
    output_state: OutputState,
    seat_state: SeatState,
    cfg: PanelConfig,
    layer: LayerSurface,
    renderer: Renderer,
    /// Dimensioni in pixel logici.
    width: u32,
    height: u32,
    /// Scala intera comunicata dal compositor.
    scale: i32,
    configured: bool,
    exit: bool,
    windows: Vec<Window>,
    _toplevel_manager: Option<ZwlrForeignToplevelManagerV1>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    /// Posizione del mouse sulla barra, in pixel logici.
    pointer_pos: Option<Pos2>,
    hover: Option<Target>,
}

impl App {
    /// Indici (in `self.windows`) delle finestre da mostrare.
    fn visible(&self) -> Vec<usize> {
        self.windows.iter().enumerate().filter(|(_, w)| w.ready).map(|(i, _)| i).collect()
    }

    fn layout(&self) -> layout::Layout {
        layout::compute(&self.cfg, self.width as f32, self.height as f32, self.visible().len())
    }

    pub(crate) fn redraw(&mut self) {
        if !self.configured {
            return;
        }
        let views: Vec<WindowView> = self
            .visible()
            .into_iter()
            .map(|i| {
                let w = &self.windows[i];
                WindowView {
                    title: w.title.clone(),
                    app_id: w.app_id.clone(),
                    active: w.active,
                    minimized: w.minimized,
                }
            })
            .collect();
        // Se l'elenco cambia, ricalcola cosa c'è sotto il mouse.
        self.hover = self.pointer_pos.and_then(|p| self.layout().hit(p));
        self.layer.wl_surface().set_buffer_scale(self.scale);
        self.renderer.draw(self.width, self.height, self.scale as f32, &views, self.hover);
    }

    fn set_pointer(&mut self, pos: Option<Pos2>) {
        self.pointer_pos = pos;
        let new = pos.and_then(|p| self.layout().hit(p));
        if new != self.hover {
            self.redraw();
        }
    }

    /// Clic sinistro. Su un pulsante: come in Windows, porta in primo piano,
    /// oppure riduce a icona se è già quella in primo piano.
    fn left_click(&mut self) {
        let Some(target) = self.pointer_pos.and_then(|p| self.layout().hit(p)) else {
            return;
        };
        match target {
            Target::Window(i) => {
                let Some(&idx) = self.visible().get(i) else { return };
                let w = &self.windows[idx];
                let Some(seat) = &self.seat else { return };
                if w.minimized {
                    w.handle.unset_minimized();
                    w.handle.activate(seat);
                } else if w.active {
                    w.handle.set_minimized();
                } else {
                    w.handle.activate(seat);
                }
            }
            // Ancora da fare: menu Start, Mostra desktop, calendario.
            Target::Start | Target::ShowDesktop | Target::Clock => {}
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        self.scale = new_factor.max(1);
        self.redraw();
    }

    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        self.width = NonZeroU32::new(configure.new_size.0).map_or(self.width, NonZeroU32::get);
        self.height = NonZeroU32::new(configure.new_size.1).map_or(self.height, NonZeroU32::get);
        self.configured = true;
        self.redraw();
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.is_none() {
            self.seat = Some(seat);
        }
    }

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        // Il seat serve ad `activate`; lo memorizziamo qui perché `new_seat` può
        // arrivare in un momento in cui non ci interessa ancora.
        if self.seat.is_none() {
            self.seat = Some(seat.clone());
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.as_ref() == Some(&seat) {
            self.seat = None;
        }
    }
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            if self.layer.wl_surface() != &event.surface {
                continue;
            }
            let pos = Pos2::new(event.position.0 as f32, event.position.1 as f32);
            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => self.set_pointer(Some(pos)),
                PointerEventKind::Leave { .. } => self.set_pointer(None),
                PointerEventKind::Press { button, .. } if button == BTN_LEFT => {
                    self.pointer_pos = Some(pos);
                    self.left_click();
                }
                _ => {}
            }
        }
    }
}

delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(App);
