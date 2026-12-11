//! lumeju-desktop v1: sfondo + icone in griglia fissa, senza file manager.
//! Un processo indipendente come gli altri: legge la cartella del desktop
//! ([desktop] dir, poi XDG_DESKTOP_DIR, poi ~/Desktop), disegna le icone in
//! griglia fissa (come i preferiti del menu), salva le celle in [[desktop.items]].
//! Doppio clic = Apri. Tasto destro = Apri / Apri come amministratore / Proprieta`.
//! Trascinamento = solo spostamento di cella (scambio se occupata).
//! Niente Taglia/Copia/Incolla, niente drag-and-drop di file, niente USB sul desktop.
mod icons; mod state; mod ui; mod wallpaper;
use std::num::NonZeroU32;
use icons::IconLoader;
use lumeju_common::{config, config::DesktopConfig, i18n::Translator};
use lumeju_gfx::{Canvas, Gpu};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState}, delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{calloop::{EventLoop, timer::{TimeoutAction, Timer}}, calloop_wayland_source::WaylandSource, client::{globals::registry_queue_init, protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface}, Connection, QueueHandle}},
    registry::{ProvidesRegistryState, RegistryState}, registry_handlers,
    seat::{keyboard::{KeyEvent, KeyboardHandler, Keysym}, pointer::{PointerEvent, PointerEventKind, PointerHandler, BTN_LEFT, BTN_RIGHT}, Capability, SeatHandler, SeatState},
    shell::{wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure}, WaylandSurface},
    shm::{Shm, ShmHandler},
};
use state::{Outcome, State};
use wallpaper::WallpaperLoader;
fn main() {
    let cfg = config::load_desktop();
    let _tr = Translator::load(&cfg.language);
    let st = State::new(cfg.clone());
    let conn = Connection::connect_to_env().expect("impossibile collegarsi a Wayland");
    let (globals, event_queue) = registry_queue_init(&conn).expect("registro Wayland");
    let qh = event_queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).expect("manca wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("manca wlr-layer-shell");
    let shm = Shm::bind(&globals, &qh).expect("manca wl_shm");
    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Background, Some("lumeju-desktop"), None);
    layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    layer.set_size(0, 0);
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.commit();
    let (gpu, first_surface) = Gpu::new(&conn, layer.wl_surface());
    let canvas = Canvas::new(&gpu, first_surface);
    let icons = IconLoader::new(&cfg.icons);
    let wallpaper = WallpaperLoader::new();
    let mut app = App { registry_state: RegistryState::new(&globals), output_state: OutputState::new(&globals, &qh), seat_state: SeatState::new(&globals, &qh), shm, cfg, st, layer, gpu, canvas, icons, wallpaper, width: 800, height: 600, scale: 1, configured: false, exit: false, pointer: None, last_redraw: std::time::Instant::now() - std::time::Duration::from_millis(100) };
    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("ciclo di eventi");
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue).insert(handle.clone()).expect("sorgente Wayland");
    // Rescan ogni 10 s: ridisegna SOLO se e' apparso/sparso qualcosa, non sempre.
    handle.insert_source(Timer::from_duration(std::time::Duration::from_secs(10)), |_, _, app| { if app.st.rescan() { app.redraw(); } TimeoutAction::ToDuration(std::time::Duration::from_secs(10)) }).expect("timer rescan");
    while !app.exit { event_loop.dispatch(None, &mut app).expect("errore nel ciclo di eventi"); }
    drop(app.canvas); drop(app.layer);
}
struct App {
    registry_state: RegistryState, output_state: OutputState, seat_state: SeatState, shm: Shm,
    cfg: DesktopConfig, st: State, layer: LayerSurface, gpu: Gpu, canvas: Canvas, icons: IconLoader, wallpaper: WallpaperLoader,
    width: u32, height: u32, scale: i32, configured: bool, exit: bool, pointer: Option<wl_pointer::WlPointer>, last_redraw: std::time::Instant,
}
impl App {
    fn redraw(&mut self) {
        if !self.configured { return; }
        // Throttle a max ~30 fps: pcmanfm non ridisegna piu' veloce dello schermo.
        // Prima ogni evento di mouse faceva un frame intero 1920x1080 in software: da li` gli scatti.
        // Se arriva un altro redraw entro 33ms, lo si salta: il prossimo evento lo fara` dopo.
        // Il drag resta fluido perche' 30 fps bastano a seguire il mouse.
        // Punto debole n.2 di prima: throttle a 33ms anche durante il drag = max 30 fps, il mouse va a 120Hz.
        // Durante il drag: max 60 fps (16ms), fuori dal drag: max 30 fps (33ms). Le aree sono prefissate,
        // quindi il drag non deve ricalcolare niente, solo spostare il fantasma.
        let limit = if self.st.dragging.is_some() { 16 } else { 33 };
        let now = std::time::Instant::now();
        if now.duration_since(self.last_redraw).as_millis() < limit { return; }
        self.last_redraw = now;
        let scale = self.scale;
        self.layer.wl_surface().set_buffer_scale(scale);
        let (st, cfg, icons, wallpaper) = (&self.st, &self.cfg, &mut self.icons, &mut self.wallpaper);
        self.canvas.draw(&self.gpu, self.width, self.height, scale as f32, cfg.colors.bar_bg, |ui| { ui::draw(ui, st, cfg, icons, wallpaper, scale as f32); });
    }
    fn redraw_force(&mut self) {
        // Salta il throttle per l'ultimo frame (rilascio drag / chiusura menu): deve vedersi subito.
        self.last_redraw = std::time::Instant::now() - std::time::Duration::from_millis(100);
        self.redraw();
    }
    fn apply(&mut self, o: Outcome) {
        if o == Outcome::Redraw {
            // Se non stiamo piu' trascinando, il frame e' quello finale: forzalo, non throttlarlo.
            if self.st.dragging.is_none() { self.redraw_force(); } else { self.redraw(); }
        }
        if o == Outcome::Close { self.exit = true; }
    }
}
impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, f: i32) { self.scale = f.max(1); self.redraw(); }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}
impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState { &mut self.output_state }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}
impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) { self.exit = true; }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        self.width = NonZeroU32::new(c.new_size.0).map_or(self.width, NonZeroU32::get);
        self.height = NonZeroU32::new(c.new_size.1).map_or(self.height, NonZeroU32::get);
        self.st.relayout(self.width as f32, self.height as f32);
        self.configured = true; self.redraw();
    }
}
impl ShmHandler for App { fn shm_state(&mut self) -> &mut Shm { &mut self.shm } }
impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState { &mut self.seat_state }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer && self.pointer.is_none() { self.pointer = self.seat_state.get_pointer(qh, &seat).ok(); }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer { if let Some(p) = self.pointer.take() { p.release(); } }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}
impl KeyboardHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {}
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {}
    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, e: KeyEvent) {
        if e.keysym == Keysym::Escape { let o = self.st.key_escape(); self.apply(o); }
    }
    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}
    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: smithay_client_toolkit::seat::keyboard::Modifiers, _: smithay_client_toolkit::seat::keyboard::RawModifiers, _: u32) {}
}
impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for ev in events {
            if self.layer.wl_surface() != &ev.surface { continue; }
            let (x, y) = (ev.position.0 as f32, ev.position.1 as f32);
            let o = match ev.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => self.st.motion(x, y),
                PointerEventKind::Leave { .. } => self.st.leave(),
                PointerEventKind::Press { button, .. } if button == BTN_LEFT => self.st.press(x, y, false),
                PointerEventKind::Press { button, .. } if button == BTN_RIGHT => self.st.press(x, y, true),
                PointerEventKind::Release { button, .. } if button == BTN_LEFT => self.st.release(x, y),
                _ => Outcome::None,
            };
            self.apply(o);
        }
    }
}
delegate_registry!(App);
impl ProvidesRegistryState for App { fn registry(&mut self) -> &mut RegistryState { &mut self.registry_state } registry_handlers![OutputState, SeatState]; }
smithay_client_toolkit::delegate_dispatch2!(App);
