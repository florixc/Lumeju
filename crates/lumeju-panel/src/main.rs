//! lumeju-panel v0.1, passo 2: barra statica disegnata con egui su wgpu,
//! ancorata in basso con wlr-layer-shell. Ancora niente finestre né input.

mod bar;
mod render;
mod toplevels;

use std::num::NonZeroU32;

use lumeju_common::config;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::client::{
        globals::registry_queue_init,
        protocol::{wl_output, wl_surface},
        Connection, QueueHandle,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
};

use bar::WindowView;
use render::Renderer;
use toplevels::Window;
use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1;

fn main() {
    let cfg = config::load_panel();
    let height = cfg.panel.height;

    let conn = Connection::connect_to_env().expect("impossibile collegarsi a Wayland");
    let (globals, mut event_queue) = registry_queue_init(&conn).expect("registro Wayland");
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh).expect("manca wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh)
        .expect("il compositor non offre wlr-layer-shell (serve labwc o simile)");

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(
        &qh,
        surface,
        Layer::Top,
        Some("lumeju-panel"),
        None,
    );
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
        layer,
        renderer,
        width: 1,
        height,
        scale: 1,
        configured: false,
        exit: false,
        windows: Vec::new(),
        _toplevel_manager: toplevel_manager,
    };

    while !app.exit {
        event_queue.blocking_dispatch(&mut app).expect("errore Wayland");
    }
    // La superficie wgpu va distrutta prima del layer surface.
    drop(app.renderer);
    drop(app.layer);
}

struct App {
    registry_state: RegistryState,
    output_state: OutputState,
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
}

impl App {
    fn redraw(&mut self) {
        if !self.configured {
            return;
        }
        let views: Vec<WindowView> = self
            .windows
            .iter()
            .filter(|w| w.ready)
            .map(|w| WindowView {
                title: w.title.clone(),
                app_id: w.app_id.clone(),
                active: w.active,
                minimized: w.minimized,
            })
            .collect();
        self.layer.wl_surface().set_buffer_scale(self.scale);
        self.renderer.draw(self.width, self.height, self.scale as f32, &views);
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

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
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

delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState];
}

smithay_client_toolkit::delegate_dispatch2!(App);
