// lumeju-compositor - Passo Wayland 2 (fix8): ListeningSocket grezzo + accept manuale
// La ListeningSocketSource di Smithay non passa il DisplayHandle, quindi faccio accept io.
mod config;
mod decorations;
mod session;

use lumeju_common::config as common_config;
use smithay::reexports::wayland_server::{Display, ListeningSocket};
use smithay::reexports::calloop::EventLoop;
use smithay::wayland::compositor::{CompositorState, CompositorHandler, CompositorClientState};
use smithay::backend::renderer::utils::on_commit_buffer_handler;
use smithay::wayland::shell::xdg::{XdgShellState, XdgShellHandler, ToplevelSurface, PopupSurface, PositionerState};
use smithay::wayland::shell::xdg::decoration::{XdgDecorationState, XdgDecorationHandler};
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode;
use smithay::wayland::shm::{ShmState, ShmHandler};
use smithay::reexports::wayland_server::protocol::wl_shm::Format;
use smithay::output::{Output, Mode, PhysicalProperties, Subpixel};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::selection::SelectionHandler;
use smithay::wayland::selection::data_device::{ClientDndGrabHandler, DataDeviceState, DataDeviceHandler, ServerDndGrabHandler};
use smithay::delegate_data_device;
use smithay::delegate_output;
use smithay::wayland::buffer::BufferHandler;
use smithay::input::{SeatHandler, SeatState, Seat};
use smithay::input::keyboard::XkbConfig;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge;
use smithay::delegate_compositor;
use smithay::delegate_xdg_shell;
use smithay::delegate_shm;
use smithay::delegate_seat;
use smithay::delegate_xdg_decoration;
use smithay::utils::Serial;
use smithay::desktop::utils::send_frames_surface_tree;
use smithay::reexports::wayland_server::protocol::wl_seat::WlSeat;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::Client;
use smithay::backend::renderer::{gles::GlesRenderer, Bind, Frame, Renderer, damage::OutputDamageTracker};
use smithay::backend::winit::{self, WinitEvent, WinitGraphicsBackend, WinitInput};
use smithay::backend::input::{InputEvent, InputBackend, KeyboardKeyEvent, PointerButtonEvent, PointerMotionEvent, ButtonState, Event, AbsolutePositionEvent, PointerAxisEvent, Axis};
use smithay::input::keyboard::FilterResult;
use smithay::utils::SERIAL_COUNTER;
use smithay::desktop::WindowSurfaceType;
use smithay::desktop::{Space, Window, LayerSurface, PopupManager, PopupKind, find_popup_root_surface, get_popup_toplevel_coords, PopupKeyboardGrab, PopupPointerGrab};
use smithay::backend::renderer::element::surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement};
use smithay::backend::renderer::{ImportAll, ImportMem};
use smithay::backend::renderer::element::{render_elements, memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement}};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::Kind;
use smithay::output::Output as SmithayOutput;
use smithay::utils::{Logical, Point, Rectangle, Size, Transform, Scale};
use smithay::input::keyboard::KeyboardHandle;
use smithay::input::pointer::{CursorImageStatus, PointerHandle, PointerInnerHandle, MotionEvent, ButtonEvent, PointerGrab, GrabStartData, Focus, RelativeMotionEvent, AxisFrame, GestureSwipeBeginEvent, GestureSwipeUpdateEvent, GestureSwipeEndEvent, GesturePinchBeginEvent, GesturePinchUpdateEvent, GesturePinchEndEvent, GestureHoldBeginEvent, GestureHoldEndEvent};
use smithay::reexports::calloop::generic::Generic;
use smithay::wayland::compositor::{with_states, with_surface_tree_downward, TraversalAction};
use smithay::desktop::space::SpaceElement;

// Elementi renderizzabili: superficie Wayland + barra titolo a tinta piena
render_elements! {
    pub LumejuRenderElement<R> where R: ImportAll + ImportMem;
    Window = WaylandSurfaceRenderElement<R>,
    Memory = MemoryRenderBufferRenderElement<R>,
}

// Debug per gli elementi: lo vuole DrmOutputManager::initialize_output
impl<R> std::fmt::Debug for LumejuRenderElement<R>
where
    R: ImportAll + ImportMem,
    R::TextureId: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Window(a) => f.debug_tuple("Window").field(a).finish(),
            Self::Memory(a) => f.debug_tuple("Memory").field(a).finish(),
            Self::_GenericCatcher(a) => f.debug_tuple("_GenericCatcher").field(a).finish(),
        }
    }
}

// Decorazione Lumeju: barra titolo 28px sopra la finestra, X di 28px a destra.
// Per ora solo la barra colorata, senza testo: foot disegna ancora la sua barra
// (CSD), quindi se ne vedranno due. Al prossimo passo implementiamo il protocollo
// decorazioni cosi' foot toglie la sua.
const TITLEBAR_H: i32 = 28;
const CLOSE_BTN_W: i32 = 28;
const TITLEBAR_COLOR: [f32; 4] = [0.16, 0.16, 0.20, 1.0];

// Finestra arrotolata (riduci): contenuto nascosto, resta solo la barra
#[derive(Clone)]
struct ShadedWindow {
    window: Window,
    loc: Point<i32, Logical>,
    size: Size<i32, Logical>,
}

// Finestra che si sta trascinando dalla barra: punto di partenza del mouse e della finestra
#[derive(Clone)]
struct MovingWindow {
    window: Window,
    start_pointer: Point<f64, Logical>,
    start_loc: Point<i32, Logical>,
    shaded: bool,
}

// Finestra ingrandita + geometria da ripristinare
#[derive(Clone)]
struct MaximizedWindow {
    window: Window,
    loc: Point<i32, Logical>,
    size: Size<i32, Logical>,
}

struct State {
    space: Space<Window>,
    seat: Seat<Self>,
    compositor: CompositorState,
    compositor_client_state: CompositorClientState,
    xdg_shell: XdgShellState,
    popups: PopupManager,
    // Geometria salvata da me: pending/coords di Smithay al render tornano (0,0)
    popup_list: Vec<(PopupSurface, Rectangle<i32, Logical>)>,
    decoration: XdgDecorationState,
    shm: ShmState,
    seat_state: SeatState<Self>,
    output_manager: OutputManagerState,
    data_device_state: DataDeviceState,
    output: Output,
    backend: Option<WinitGraphicsBackend<GlesRenderer>>,
    drm: Option<session::DrmBackend>,
    cursor: MemoryRenderBuffer,
    damage: Option<OutputDamageTracker>,
    // Barra titolo disegnata in pixel: la ridisegno solo quando cambia la larghezza.
    titlebar: MemoryRenderBuffer,
    titlebar_width: i32,
    // Font per il titolo, None se nessun font di sistema trovato
    font: Option<fontdue::Font>,
    // Finestre arrotolate con riduci: solo barra visibile
    shaded: Vec<ShadedWindow>,
    // Finestra ingrandita, con la geometria da ripristinare
    maximized: Option<MaximizedWindow>,
    // Finestra che si sta trascinando dalla barra, se ce n'e' una
    moving: Option<MovingWindow>,
    // Ultimo ridisegno durante un trascinamento: per non inseguire ogni evento del mouse
    last_drag_render: Option<std::time::Instant>,
    // Ultimo clic sulla barra: per il doppio clic ingrandisci/ripristina
    last_title_click: Option<(Window, std::time::Instant, Point<f64, Logical>)>,

    // Configurazione da lumeju-common (predefiniti + .conf)
    cfg: common_config::CompositorConfig,
}

impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState { &mut self.compositor }
    fn client_compositor_state<'a>(&self, _client: &'a Client) -> &'a CompositorClientState {
        unsafe { &*( &self.compositor_client_state as *const CompositorClientState ) }
    }
    fn commit(&mut self, surface: &WlSurface) {
        // Senza questo view() resta None e render_elements_from_surface_tree torna 0:
        // importa il buffer e aggiorna RendererSurfaceState
        on_commit_buffer_handler::<State>(surface);
        // Popup: senza questo il menu non riceve mai il configure e resta vuoto
        self.popups.commit(surface);
        // DEBUG popup: il menu ha committato? con che geometria?
        if let Some(PopupKind::Xdg(x)) = self.popups.find_popup(surface) {
            // Configure iniziale DOPO il primo commit, come Kaze.
            // In new_popup il pending non e' ancora applicato e Qt
            // riceveva il configure troppo presto e non disegnava mai.
            if !x.is_initial_configure_sent() {
                match x.send_configure() {
                    Ok(serial) => println!("POPUP configure iniziale mandato serial={:?}", serial),
                    Err(e) => println!("POPUP configure ERRORE: {:?}", e),
                }
            }
            let g = x.with_pending_state(|s| s.geometry);
            println!("POPUP commit geo={:?} lista={}", g, self.popup_list.len());
            // Aggiorno la cache: il reposition cambia la geometria.
            // Solo se non vuota: se il pending fosse stato consumato,
            // non sovrascrivo la cache buona con (0,0).
            if g.size.w > 0 && g.size.h > 0 {
                for (p, cached) in &mut self.popup_list {
                    if p.wl_surface() == surface {
                        *cached = g;
                    }
                }
            }
        }
        // foot ha disegnato: trova la sua Window e chiedi il redraw, solo lei
        for w in self.space.elements().cloned().collect::<Vec<_>>() {
            if w.toplevel().map(|t| t.wl_surface() == surface).unwrap_or(false) {
                w.on_commit();
            }
        }
        // Render solo qui: foot ha disegnato davvero, non a ogni evento Winit
        segna_redraw(self, true);
    }
}
impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState { &mut self.xdg_shell }
    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        println!("TOPLEVEL nuovo! lo mappo nello Space e gli do il focus tastiera");
        let window = Window::new_wayland_window(surface);
        window.set_activate(true);
        // La finestra va 28px piu' in basso: sopra ci sta la barra titolo Lumeju
        self.space.map_element(window.clone(), (100, 100 + TITLEBAR_H), false);
        // Focus tastiera: senza questo foot non riceve i tasti
        let seat = self.seat.clone();
        let surface = window.toplevel().unwrap().wl_surface().clone();
        seat.get_keyboard().unwrap().set_focus(self, Some(surface), 0.into());
        let _ = window.toplevel().unwrap().send_configure();
    }
    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        unconstrain_popup(&self.space, &self.output, &surface);
        // Geometria dopo unconstrain: me la salvo, al render pending torna (0,0)
        let g = surface.with_pending_state(|s| s.geometry);
        println!("POPUP nuovo geo={:?}", g);
        let _ = self.popups.track_popup(PopupKind::Xdg(surface.clone()));
        // 0.4: PopupManager non si puo' iterare, la lista la tengo io
        self.popup_list.push((surface.clone(), g));
        // Configure iniziale: NON qui, la mando nel commit handler dopo
        // popups.commit (come Kaze). Qui Qt la riceve troppo presto
        // e non disegna mai il menu.
    }
    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        // Qt manda `reposition` appena crea il menu e aspetta `repositioned`
        // prima di disegnare: senza, il menu resta invisibile.
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        // Il client ha chiesto di riposizionare il menu: ricalcola dentro l'output
        unconstrain_popup(&self.space, &self.output, &surface);
        let _ = surface.send_repositioned(token);
        let _ = surface.send_configure();
    }
    fn move_request(&mut self, _surface: ToplevelSurface, _seat: WlSeat, _serial: Serial) {}
    fn resize_request(&mut self, _surface: ToplevelSurface, _seat: WlSeat, _serial: Serial, _edges: ResizeEdge) {}
    fn grab(&mut self, surface: PopupSurface, seat: WlSeat, serial: Serial) {
        // Grab del menu: tastiera e puntatore vanno al menu, il clic fuori lo chiude.
        // In 0.4 grab() riceve WlSeat, lo converto in Seat.
        let Some(seat) = Seat::from_resource(&seat) else { return };
        let popup = PopupKind::Xdg(surface);
        let Ok(root) = find_popup_root_surface(&popup) else { return };
        let Ok(grab) = self.popups.grab_popup(root, popup, &seat, serial) else { return };
        // 0.4: set_grab torna (), non Result: lo chiamo e basta
        if let Some(kb) = seat.get_keyboard() {
            kb.set_grab(self, PopupKeyboardGrab::new(&grab), serial);
        }
        if let Some(pointer) = seat.get_pointer() {
            pointer.set_grab(self, PopupPointerGrab::new(&grab), serial, Focus::Keep);
        }
    }
}

// Decorazioni lato server: Lumeju disegna la barra, foot toglie la sua.
// Qualunque cosa chieda il client, la risposta e' sempre ServerSide.
impl XdgDecorationHandler for State {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(DecorationMode::ServerSide);
        });
        toplevel.send_configure();
    }
    fn request_mode(&mut self, toplevel: ToplevelSurface, _mode: DecorationMode) {
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(DecorationMode::ServerSide);
        });
        toplevel.send_configure();
    }
    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(DecorationMode::ServerSide);
        });
        toplevel.send_configure();
    }
}
impl ShmHandler for State {
    fn shm_state(&self) -> &ShmState { &self.shm }
}
impl BufferHandler for State {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}
impl SeatHandler for State {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;
    fn seat_state(&mut self) -> &mut SeatState<Self> { &mut self.seat_state }
    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&Self::KeyboardFocus>) {}
    fn cursor_image(&mut self, _seat: &Seat<Self>, _image: smithay::input::pointer::CursorImageStatus) {}
}

impl OutputHandler for State {}
impl ClientDndGrabHandler for State {}
impl ServerDndGrabHandler for State {}
impl SelectionHandler for State {
    type SelectionUserData = ();
}
impl DataDeviceHandler for State {
    fn data_device_state(&self) -> &DataDeviceState { &self.data_device_state }
}
delegate_compositor!(State);
delegate_output!(State);
delegate_data_device!(State);
delegate_xdg_shell!(State);
delegate_shm!(State);
delegate_seat!(State);
delegate_xdg_decoration!(State);


fn libc_getuid() -> u32 {
    // uid da /proc/self/loginuid, senza crate extra
    std::fs::read_to_string("/proc/self/loginuid").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(1000)
}

fn prende_lock(path: &str) -> Result<std::fs::File, String> {
    use std::io::Write;
    // Provo a creare il lock: se non esiste, sono il primo e lo prendo
    match std::fs::OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut f) => {
            let _ = writeln!(f, "{}", std::process::id());
            println!("Lumeju single-instance: lock preso, sono il primo (PID {})", std::process::id());
            Ok(f)
        }
        Err(_) => {
            // Lock esiste: leggo il pid dentro
            if let Ok(pid_txt) = std::fs::read_to_string(path) {
                if let Ok(pid) = pid_txt.trim().parse::<u32>() {
                    // Il pid e ancora vivo?
                    let vivo = std::path::Path::new(&format!("/proc/{}/cmdline", pid)).exists();
                    if vivo {
                        return Err(format!("Lumeju gia in esecuzione (PID {}), non ne parto un secondo. Chiudi prima quello.", pid));
                    }
                    // Pid morto = crash prima: pulisco il lock vecchio e riprovo
                    println!("Lumeju single-instance: trovo lock vecchio di PID {} morto, lo pulisco e riparto.", pid);
                    let _ = std::fs::remove_file(path);
                    return prende_lock(path);
                }
            }
            Err("Lumeju gia in esecuzione, non ne parto un secondo.".to_string())
        }
    }
}

// Superficie sotto il cursore: (surface, origine della surface nello spazio globale)
// Il menu deve restare dentro l'output: se il clic e' vicino al bordo,
// il positioner lo farebbe uscire e il menu resterebbe tagliato.
fn unconstrain_popup(space: &Space<Window>, output: &Output, popup: &PopupSurface) {
    let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else { return };
    let Some(window) = space.elements().find(|w| w.toplevel().map(|t| t.wl_surface() == &root).unwrap_or(false)) else { return };
    let Some(window_geo) = space.element_geometry(window) else { return };
    let Some(output_geo) = space.output_geometry(output) else { return };
    let mut target = output_geo;
    target.loc -= get_popup_toplevel_coords(&PopupKind::Xdg(popup.clone()));
    target.loc -= window_geo.loc;
    popup.with_pending_state(|state| {
        state.geometry = state.positioner.get_unconstrained_geometry(target);
    });
}

fn superficie_sotto(state: &State, loc: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
    // Popup sopra tutto: se il puntatore e' sul menu, il focus va al menu,
    // non alla finestra sotto. Senza questo i clic sul menu finiscono a foot.
    for (popup, geo) in state.popup_list.iter().cloned() {
        let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else { continue };
        let Some(window) = state.space.elements().find(|w| w.toplevel().map(|t| t.wl_surface() == &root).unwrap_or(false)) else { continue };
        let loc_l = state.space.element_location(window).unwrap_or((100, 100).into());
        // Geometria dalla mia cache, non da get_popup_toplevel_coords (torna 0,0)
        let popup_loc = (loc_l + geo.loc).to_f64();
        let size = geo.size.to_f64();
        // 0.4.4: to_i32_round() e' generico, il compilatore non inferisce i32:
        // converto a mano con round() as i32
        let popup_i = Point::<i32, Logical>::from((popup_loc.x.round() as i32, popup_loc.y.round() as i32));
        let size_i = Size::<i32, Logical>::from((size.w.round() as i32, size.h.round() as i32));
        let loc_i = Point::<i32, Logical>::from((loc.x.round() as i32, loc.y.round() as i32));
        let rect = Rectangle::new(popup_i, size_i);
        if rect.contains(loc_i) {
            return Some((popup.wl_surface().clone(), popup_loc));
        }
    }
    state.space.element_under(loc).and_then(|(window, window_loc)| {
        window.surface_under(loc - window_loc.to_f64(), WindowSurfaceType::ALL)
            .map(|(surface, surface_loc)| (surface, (window_loc + surface_loc).to_f64()))
    })
}

// Trascinamento con PointerGrab: Smithay consegna movimento e rilascio al grab
// finche' e' attivo, anche se il mouse esce dalla finestra. Cosi' il trascinamento
// non resta piu' attaccato e il clic dopo non lo fa ripartire.
struct MoveGrab {
    start_data: GrabStartData<State>,
    window: Window,
    start_pointer: Point<f64, Logical>,
    start_loc: Point<i32, Logical>,
    shaded: bool,
}

impl MoveGrab {
    fn new(start_data: GrabStartData<State>, window: Window, start_loc: Point<i32, Logical>, shaded: bool) -> Self {
        let start_pointer = start_data.location;
        Self { start_data, window, start_pointer, start_loc, shaded }
    }
}

impl PointerGrab<State> for MoveGrab {
    fn motion(&mut self, data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _focus: Option<(WlSurface, Point<f64, Logical>)>, event: &MotionEvent) {
        let loc = event.location;
        let new_loc = self.start_loc + (loc - self.start_pointer).to_i32_round();
        if self.shaded {
            if let Some(sh) = data.shaded.iter_mut().find(|x| x.window == self.window) { sh.loc = new_loc; }
        } else {
            data.space.map_element(self.window.clone(), new_loc, false);
        }
        // Throttle: al massimo un render ogni 16ms, e senza frame callback
        // (il contenuto non cambia, basta riposizionare il buffer gia' disegnato)
        let now = std::time::Instant::now();
        let pronto = data.last_drag_render.map(|t| now.duration_since(t).as_millis() >= 16).unwrap_or(true);
        if pronto {
            data.last_drag_render = Some(now);
            segna_redraw(data, false);
        }
    }
    fn button(&mut self, data: &mut State, handle: &mut PointerInnerHandle<'_, State>, event: &ButtonEvent) {
        if event.state == ButtonState::Released {
            handle.unset_grab(self, data, event.serial, event.time, true);
            segna_redraw(data, true);
        }
    }
    fn start_data(&self) -> &GrabStartData<State> { &self.start_data }
    fn relative_motion(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _focus: Option<(WlSurface, Point<f64, Logical>)>, _event: &RelativeMotionEvent) {}
    fn axis(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: AxisFrame) {}
    fn frame(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>) {}
    fn gesture_swipe_begin(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: &GestureSwipeBeginEvent) {}
    fn gesture_swipe_update(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: &GestureSwipeUpdateEvent) {}
    fn gesture_swipe_end(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: &GestureSwipeEndEvent) {}
    fn gesture_pinch_begin(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: &GesturePinchBeginEvent) {}
    fn gesture_pinch_update(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: &GesturePinchUpdateEvent) {}
    fn gesture_pinch_end(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: &GesturePinchEndEvent) {}
    fn gesture_hold_begin(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: &GestureHoldBeginEvent) {}
    fn gesture_hold_end(&mut self, _data: &mut State, _handle: &mut PointerInnerHandle<'_, State>, _event: &GestureHoldEndEvent) {}
    fn unset(&mut self, _data: &mut State) {}
}

// Fase 2: nessuno chiama render dentro gli handler input.
// Gli handler segnano solo che c'e' da ridisegnare; il render vero avviene
// una sola volta dopo ogni giro di eventi, come il frame dell'output in labwc.
static DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DIRTY_CB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn segna_redraw(_state: &mut State, frame_callback: bool) {
    DIRTY.store(true, std::sync::atomic::Ordering::SeqCst);
    if frame_callback {
        DIRTY_CB.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

// Eventi da winit (finestra Labwc) -> seat Lumeju -> client foot
// Movimento del mouse (assoluto): trascinamento o focus. La usano sia winit
// (PointerMotionAbsolute) sia libinput (PointerMotion relativo: la posizione
// assoluta la calcola chi chiama, da current_location + delta).
fn moto_pointer(state: &mut State, loc: Point<f64, Logical>, time: u32) {

    let serial = SERIAL_COUNTER.next_serial();
    // Trascinamento: la posizione segue ogni evento del mouse, ma il ridisegno
    // al massimo ogni 16ms: in VM ogni render e' lento, inseguire ogni evento
    // fa restare indietro e la finestra salta a scatti.
    // position() e in Raw, il compositor ragiona in Logical (scala 1:1 qui)
    let focus = superficie_sotto(state, loc);
    if let Some(pointer) = state.seat.get_pointer() {
        let motion = MotionEvent { location: loc, serial, time };
        pointer.motion(state, focus, &motion);
        pointer.frame(state);
        // Moto = cursore: senza un render esplicito il cursore resta fermo
        // (in DRM render() e' solo Winit). Throttle a 16ms come il drag.
        {
            let now = std::time::Instant::now();
            let pronto = state.last_drag_render.map(|t| now.duration_since(t).as_millis() >= 16).unwrap_or(true);
            if pronto && state.drm.is_some() {
                state.last_drag_render = Some(now);
                crate::session::ridisegna(state);
            }
        }
    }
}

// Coordinate assolute: sotto Winit position() e' gia' in pixel, sotto libinput
// e' in Raw del tablet (VirtualBox: 0..65535). Se il valore supera l'output,
// e' Raw e va scalato; altrimenti e' gia' in pixel e non si tocca.
fn assoluto_a_logico(state: &State, raw: (f64, f64)) -> Point<f64, Logical> {
    let (rx, ry) = raw;
    let mut loc: Point<f64, Logical> = Point::from((rx, ry));
    if let Some(geom) = state.space.output_geometry(&state.output) {
        let g = geom.to_f64();
        if rx > g.size.w || ry > g.size.h {
            const ABS_MAX: f64 = 65535.0;
            loc.x = rx * g.size.w / ABS_MAX;
            loc.y = ry * g.size.h / ABS_MAX;
        }
        loc.x = loc.x.clamp(g.loc.x, g.loc.x + g.size.w);
        loc.y = loc.y.clamp(g.loc.y, g.loc.y + g.size.h);
    }
    loc
}

fn gestisci_input<B: InputBackend>(state: &mut State, ev: InputEvent<B>) {
    match ev {
        InputEvent::Keyboard { event } => {
            let serial = SERIAL_COUNTER.next_serial();
            if let Some(kb) = state.seat.get_keyboard() {
                kb.input(state, event.key_code(), event.state(), serial, event.time_msec(), |_, _, _| FilterResult::<()>::Forward);
            }
        }
        InputEvent::PointerMotion { event } => {
            {
            }
            // libinput: movimento relativo, accumulo sulla posizione corrente
            let delta = event.delta();
            let cur = state.seat.get_pointer().map(|p| p.current_location()).unwrap_or((0.0, 0.0).into());
            let mut loc = cur + delta;
            let out = state.space.output_geometry(&state.output).map(|r| r.size).unwrap_or((1920, 1080).into());
            loc.x = loc.x.clamp(0.0, (out.w - 1).max(0) as f64);
            loc.y = loc.y.clamp(0.0, (out.h - 1).max(0) as f64);
            moto_pointer(state, loc, event.time_msec());
        }
        InputEvent::PointerMotionAbsolute { event } => {
            {
            }
            let loc = assoluto_a_logico(state, (event.position().x, event.position().y));
            moto_pointer(state, loc, event.time_msec());
        }
        InputEvent::PointerAxis { event } => {
            // Rotella / scorrimento: prima non veniva inoltrata affatto.
            // Un AxisFrame raggruppa orizzontale + verticale in un'unica azione.
            // amount() = continuo (touchpad), amount_v120() = scatti rotella (120 = 1 clic).
            let mut frame = AxisFrame::new(event.time_msec())
                .source(event.source())
                .relative_direction(Axis::Horizontal, event.relative_direction(Axis::Horizontal))
                .relative_direction(Axis::Vertical, event.relative_direction(Axis::Vertical));
            if let Some(a) = event.amount(Axis::Horizontal) {
                frame = frame.value(Axis::Horizontal, a);
            }
            if let Some(a) = event.amount(Axis::Vertical) {
                frame = frame.value(Axis::Vertical, a);
            }
            if let Some(a) = event.amount_v120(Axis::Horizontal) {
                frame = frame.v120(Axis::Horizontal, a as i32);
            }
            if let Some(a) = event.amount_v120(Axis::Vertical) {
                frame = frame.v120(Axis::Vertical, a as i32);
            }
            if let Some(pointer) = state.seat.get_pointer() {
                pointer.axis(state, frame);
                pointer.frame(state);
            }
        }
        InputEvent::PointerButton { event } => {
            {
                let loc_dbg = state.seat.get_pointer().map(|p| p.current_location()).unwrap_or((0.0, 0.0).into());
                eprintln!("CLIC: {:?} btn={} t={} loc={:?}", event.state(), event.button_code(), event.time(), loc_dbg);
            }
            {
            }
            let serial = SERIAL_COUNTER.next_serial();
            // Click-to-focus: la tastiera va alla superficie sotto il cursore
            if event.state() == ButtonState::Pressed {
                // Se il rilascio precedente e' andato perso (mouse uscito dalla finestra),
                // un trascinamento vecchio resterebbe attaccato: questa pressione lo ferma
                // e NON ne inizia uno nuovo, altrimenti il clic per fermarlo lo farebbe ripartire.

                if let Some(pointer) = state.seat.get_pointer() {
                    let loc = pointer.current_location();
                    // Bottoni della barra Lumeju: riduci | ingrandisci | chiudi.
                    // Valgono anche per le finestre arrotolate (solo barra visibile).
                    let mut barre: Vec<(Window, Point<i32, Logical>, i32, bool)> = Vec::new();
                    for w in state.space.elements().cloned().collect::<Vec<_>>() {
                        let wloc = state.space.element_location(&w).unwrap_or((100, 100).into());
                        barre.push((w.clone(), wloc, w.bbox().size.w.max(100), false));
                    }
                    for sh in state.shaded.clone() {
                        barre.push((sh.window, sh.loc, sh.size.w.max(100), true));
                    }
                    let e_sinistro = event.button_code() == 0x110; // BTN_LEFT
                    // Solo il sinistro usa la barra (chiudi/ingrandisci/riduci/trascina):
                    // centrale e destro passano al client, senza trascinare o premere bottoni.
                    if !e_sinistro { barre.clear(); }
                    let mut gestito = false;
                    // Clic su una barra: prima porta in primo piano la finestra piu' in alto
                    // sotto il cursore, altrimenti il clic sembra non fare niente.
                    let mut sollevata = false;
                    for (w, wloc, bw, _) in barre.iter().rev() {
                        let barra = Rectangle::new(Point::from((wloc.x, wloc.y - TITLEBAR_H)), Size::from((*bw, TITLEBAR_H)));
                        if barra.contains(loc.to_i32_round()) {
                            state.space.raise_element(w, true);
                            sollevata = true;
                            break;
                        }
                    }
                    for (w, wloc, bw, arrotolata) in barre {
                        let base_y = wloc.y - TITLEBAR_H;
                        let chiudi = Rectangle::new(Point::from((wloc.x + bw - 28, base_y)), Size::from((28, TITLEBAR_H)));
                        let ingrandisci = Rectangle::new(Point::from((wloc.x + bw - 56, base_y)), Size::from((28, TITLEBAR_H)));
                        let riduci = Rectangle::new(Point::from((wloc.x + bw - 84, base_y)), Size::from((28, TITLEBAR_H)));
                        let p = loc.to_i32_round();
                        if chiudi.contains(p) {
                            if let Some(t) = w.toplevel() { let _ = t.send_close(); }
                            if arrotolata { state.shaded.retain(|x| x.window != w); } else { state.space.unmap_elem(&w); }
                            if let Some(m) = &state.maximized { if m.window == w { state.maximized = None; } }
                            gestito = true;
                            break;
                        } else if riduci.contains(p) {
                            if arrotolata {
                                // Riapri: rimetti in mappa con la geometria salvata
                                if let Some(sh) = state.shaded.iter().find(|x| x.window == w).cloned() {
                                    state.shaded.retain(|x| x.window != w);
                                    configura(state, &w, sh.loc, sh.size);
                                }
                            } else {
                                // Arrotola: nascondi il contenuto, resta solo la barra
                                let loc0 = state.space.element_location(&w).unwrap_or((100, 100).into());
                                let size0 = w.bbox().size;
                                state.space.unmap_elem(&w);
                                state.shaded.push(ShadedWindow { window: w.clone(), loc: loc0, size: size0 });
                                if let Some(m) = &state.maximized { if m.window == w { state.maximized = None; } }
                            }
                            gestito = true;
                            break;
                        } else if Rectangle::new(Point::from((wloc.x, base_y)), Size::from((bw, TITLEBAR_H))).contains(p) {
                            // Clic sulla barra, fuori dai bottoni: inizia il trascinamento
                            // (mai su una finestra ingrandita: quella sta a tutto schermo,
                            // mai subito dopo un trascinamento attaccato: quel clic serve a fermarlo)
                            let e_massimizzata = state.maximized.as_ref().map(|m| m.window == w).unwrap_or(false);
                                                        // Doppio clic sulla barra (non arrotolata): ingrandisci / ripristina,
                            // senza iniziare il trascinamento. Stesso toggle del bottone ingrandisci.
                            if !arrotolata {
                                let ora = std::time::Instant::now();
                                let doppio = match &state.last_title_click {
                                    Some((w0, t0, p0)) => {
                                        w0 == &w
                                            && ora.duration_since(*t0).as_millis() < 400
                                            && (p0.x - loc.x).abs() < 5.0
                                            && (p0.y - loc.y).abs() < 5.0
                                    }
                                    None => false,
                                };
                                if doppio {
                                    state.last_title_click = None;
                                    if let Some(m) = state.maximized.clone() {
                                        if m.window == w {
                                            configura(state, &w, m.loc, m.size);
                                            state.maximized = None;
                                        } else {
                                            configura(state, &m.window, m.loc, m.size);
                                            let loc0 = state.space.element_location(&w).unwrap_or((100, 100).into());
                                            let size0 = w.bbox().size;
                                            state.maximized = Some(MaximizedWindow { window: w.clone(), loc: loc0, size: size0 });
                                            let out = state.space.output_geometry(&state.output).map(|r| r.size).unwrap_or((800, 600).into());
                                            configura(state, &w, (0, TITLEBAR_H).into(), Size::from((out.w, (out.h - TITLEBAR_H).max(100))));
                                        }
                                    } else {
                                        let loc0 = state.space.element_location(&w).unwrap_or((100, 100).into());
                                        let size0 = w.bbox().size;
                                        state.maximized = Some(MaximizedWindow { window: w.clone(), loc: loc0, size: size0 });
                                        let out = state.space.output_geometry(&state.output).map(|r| r.size).unwrap_or((800, 600).into());
                                        configura(state, &w, (0, TITLEBAR_H).into(), Size::from((out.w, (out.h - TITLEBAR_H).max(100))));
                                    }
                                    gestito = true;
                                    break;
                                } else {
                                    state.last_title_click = Some((w.clone(), ora, loc));
                                }
                            }
if !e_massimizzata {
                                // Grab del puntatore: da ora il rilascio arriva anche se il mouse
                                // esce dalla finestra, e il trascinamento non resta piu' attaccato.
                                if let Some(pointer) = state.seat.get_pointer() {
                                    let grab = MoveGrab::new(
                                        GrabStartData { focus: None, button: event.button_code(), location: loc },
                                        w.clone(), wloc, arrotolata,
                                    );
                                    pointer.set_grab(state, grab, serial, Focus::Clear);
                                }
                            }
                            gestito = true;
                            break;
                        } else if ingrandisci.contains(p) {
                            // Se era arrotolata, prima la riapro
                            if arrotolata {
                                if let Some(sh) = state.shaded.iter().find(|x| x.window == w).cloned() {
                                    state.shaded.retain(|x| x.window != w);
                                    configura(state, &w, sh.loc, sh.size);
                                }
                            }
                            // Toggle ingrandisci / ripristina
                            if let Some(m) = state.maximized.clone() {
                                if m.window == w {
                                    configura(state, &w, m.loc, m.size);
                                    state.maximized = None;
                                } else {
                                    // Un'altra era ingrandita: prima la ripristino
                                    configura(state, &m.window, m.loc, m.size);
                                    let loc0 = state.space.element_location(&w).unwrap_or((100, 100).into());
                                    let size0 = w.bbox().size;
                                    state.maximized = Some(MaximizedWindow { window: w.clone(), loc: loc0, size: size0 });
                                    let out = state.space.output_geometry(&state.output).map(|r| r.size).unwrap_or((800, 600).into());
                                    configura(state, &w, (0, TITLEBAR_H).into(), Size::from((out.w, (out.h - TITLEBAR_H).max(100))));
                                }
                            } else {
                                let loc0 = state.space.element_location(&w).unwrap_or((100, 100).into());
                                let size0 = w.bbox().size;
                                state.maximized = Some(MaximizedWindow { window: w.clone(), loc: loc0, size: size0 });
                                let out = state.space.output_geometry(&state.output).map(|r| r.size).unwrap_or((800, 600).into());
                                configura(state, &w, (0, TITLEBAR_H).into(), Size::from((out.w, (out.h - TITLEBAR_H).max(100))));
                            }
                            gestito = true;
                            break;
                        }
                    }
                    // Il riduci cambia solo lo stato interno: foot non manda niente di
                    // nuovo, quindi senza un render esplicito a schermo non cambia nulla.
                    if gestito { segna_redraw(state, true); return; }
                    if sollevata { segna_redraw(state, true); }
                    match superficie_sotto(state, loc) {
                        Some((surface, _)) => {
                            if let Some(w) = state.space.element_under(loc).map(|(w, _)| w.clone()) {
                                state.space.raise_element(&w, true);
                                segna_redraw(state, true);
                            }
                            if let Some(kb) = state.seat.get_keyboard() {
                                kb.set_focus(state, Some(surface), serial);
                            }
                        }
                        None => {}
                    }
                }
            }
            if event.state() == ButtonState::Released && event.button_code() == 0x110 {
                // Fine trascinamento: un ultimo render alla posizione finale,
                // perche' l'ultimo movimento potrebbe essere stato saltato dal throttle
                if state.moving.take().is_some() {
                    segna_redraw(state, true);
                }
            }
            if let Some(pointer) = state.seat.get_pointer() {
                // ButtonEvent vuole il codice evdev u32, non l'enum MouseButton
                let btn = ButtonEvent { button: event.button_code(), state: event.state(), serial, time: event.time_msec() };
                println!("INOLTRO: btn={} stato={:?}", btn.button, btn.state);
                pointer.button(state, &btn);
                pointer.frame(state);
            }
        }
        _ => {}
    }
}

// Font di sistema per il titolo della barra
fn carica_font() -> Option<fontdue::Font> {
    for path in [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    ] {
        if let Ok(data) = std::fs::read(path) {
            if let Ok(f) = fontdue::Font::from_bytes(&data[..], fontdue::FontSettings::default()) {
                return Some(f);
            }
        }
    }
    None
}

// Colori in byte BGRA (Argb8888 in memoria e' B,G,R,A)
const BAR_BG: [u8; 4] = [51, 41, 41, 255];
const BAR_FG: [u8; 4] = [255, 255, 255, 255];

fn pixel(pixels: &mut [u8], w: i32, h: i32, x: i32, y: i32, c: [u8; 4]) {
    if x < 0 || y < 0 || x >= w || y >= h { return; }
    let i = ((y * w + x) * 4) as usize;
    pixels[i..i + 4].copy_from_slice(&c);
}

fn rect(pixels: &mut [u8], w: i32, h: i32, x: i32, y: i32, rw: i32, rh: i32, c: [u8; 4]) {
    for dy in 0..rh { for dx in 0..rw { pixel(pixels, w, h, x + dx, y + dy, c); } }
}

// Linea spessa 2px (Bresenham), per la X del chiudi
fn linea(pixels: &mut [u8], w: i32, h: i32, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
    let (mut x, mut y) = (x0, y0);
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        rect(pixels, w, h, x, y, 2, 2, c);
        if x == x1 && y == y1 { break; }
        let e2 = 2 * err;
        if e2 >= dy { err += dy; x += sx; }
        if e2 <= dx { err += dx; y += sy; }
    }
}

// Disegna tutta la barra: sfondo, menu a righe, titolo, icone riduci/ingrandisci/chiudi
fn disegna_barra(pixels: &mut [u8], w: i32, h: i32, font: Option<&fontdue::Font>) {
    for y in 0..h { for x in 0..w { pixel(pixels, w, h, x, y, BAR_BG); } }
    // Menu a sinistra: tre righe
    rect(pixels, w, h, 8, 9, 12, 2, BAR_FG);
    rect(pixels, w, h, 8, 13, 12, 2, BAR_FG);
    rect(pixels, w, h, 8, 17, 12, 2, BAR_FG);
    // Titolo Lumeju
    if let Some(font) = font {
        let mut pen_x = 32.0f32;
        for ch in "Lumeju".chars() {
            let (m, bmp) = font.rasterize(ch, 15.0);
            let top = (h - m.height as i32) / 2;
            for gy in 0..m.height {
                for gx in 0..m.width {
                    let a = bmp[gy * m.width + gx] as u32;
                    if a == 0 { continue; }
                    let x = pen_x as i32 + m.xmin + gx as i32;
                    let y = top + gy as i32;
                    if x < 0 || y < 0 || x >= w || y >= h { continue; }
                    let i = ((y * w + x) * 4) as usize;
                    for k in 0..3 {
                        pixels[i + k] = ((BAR_FG[k] as u32 * a + pixels[i + k] as u32 * (255 - a)) / 255) as u8;
                    }
                }
            }
            pen_x += m.advance_width;
        }
    }
    // Bottoni a destra: riduci, ingrandisci, chiudi (zone da 28px)
    let min_x = w - 84;
    let max_x = w - 56;
    let chiudi_x = w - 28;
    // Riduci: una riga in basso
    rect(pixels, w, h, min_x + 8, 19, 12, 2, BAR_FG);
    // Ingrandisci: quadrato vuoto
    rect(pixels, w, h, max_x + 8, 8, 12, 2, BAR_FG);
    rect(pixels, w, h, max_x + 8, 18, 12, 2, BAR_FG);
    rect(pixels, w, h, max_x + 8, 8, 2, 12, BAR_FG);
    rect(pixels, w, h, max_x + 18, 8, 2, 12, BAR_FG);
    // Chiudi: X
    linea(pixels, w, h, chiudi_x + 8, 8, chiudi_x + 20, 20, BAR_FG);
    linea(pixels, w, h, chiudi_x + 20, 8, chiudi_x + 8, 20, BAR_FG);
}

// Sposta la finestra e chiede a foot di ridisegnarsi a quella misura
fn configura(state: &mut State, w: &Window, loc: Point<i32, Logical>, size: Size<i32, Logical>) {
    state.space.map_element(w.clone(), loc, false);
    if let Some(t) = w.toplevel() {
        t.with_pending_state(|s| { s.size = Some(size); });
        let _ = t.send_configure();
    }
}

// Disegna la barra Lumeju per una finestra: ridisegna il buffer solo se cambia larghezza
fn barra_element<R>(titlebar: &mut MemoryRenderBuffer, titlebar_width: &mut i32, font: &Option<fontdue::Font>, renderer: &mut R, loc: Point<i32, Logical>, bw: i32) -> LumejuRenderElement<R>
where
    R: Renderer + ImportAll + ImportMem,
    <R as Renderer>::TextureId: Send + Clone + 'static,
{
    if *titlebar_width != bw {
        *titlebar = MemoryRenderBuffer::new(Fourcc::Argb8888, (bw, TITLEBAR_H), 1, Transform::Normal, None);
        {
            let font = font.clone();
            let mut ctx = titlebar.render();
            ctx.draw(|pixels| {
                disegna_barra(pixels, bw, TITLEBAR_H, font.as_ref());
                Result::<_, ()>::Ok(vec![Rectangle::from_size((bw, TITLEBAR_H).into())])
            }).ok();
            ctx.update_opaque_regions(Some(vec![Rectangle::from_size((bw, TITLEBAR_H).into())]));
        }
        *titlebar_width = bw;
    }
    let bar_loc = Point::from((loc.x as f64, (loc.y - TITLEBAR_H) as f64));
    let bar_el = MemoryRenderBufferRenderElement::from_buffer(
        renderer, bar_loc, titlebar, None, None, None, Kind::Unspecified,
    ).expect("barra titolo: upload in GPU fallito");
    LumejuRenderElement::Memory(bar_el)
}

// Elementi da disegnare: finestre + barre Lumeju. La usano sia winit sia DRM.
// Prende i pezzi, non &mut State intero: in DRM il renderer prende in prestito
// state.drm, e gli altri campi devono restare liberi.
fn elementi<R>(space: &Space<Window>, titlebar: &mut MemoryRenderBuffer, titlebar_width: &mut i32, font: &Option<fontdue::Font>, renderer: &mut R, shaded: &[ShadedWindow], popup_list: &[(PopupSurface, Rectangle<i32, Logical>)]) -> Vec<LumejuRenderElement<R>>
where
    R: Renderer + ImportAll + ImportMem,
    <R as Renderer>::TextureId: Send + Clone + 'static,
{
    let mut elements: Vec<LumejuRenderElement<R>> = Vec::new();
// Popup (menu tasto destro) sopra TUTTO, finestre e barre comprese
for (popup, geo) in popup_list.iter().cloned() {
    let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else { continue };
    let Some(window) = space.elements().find(|w| w.toplevel().map(|t| t.wl_surface() == &root).unwrap_or(false)) else { println!("POPUP render: finestra padre non trovata"); continue };
    let loc_l = space.element_location(window).unwrap_or((100, 100).into());
    // Geometria dalla mia cache, non da get_popup_toplevel_coords (torna 0,0)
    let popup_loc = loc_l + geo.loc;
    let surf = popup.wl_surface().clone();
    let loc_p = Point::from((popup_loc.x, popup_loc.y));
    let tree = render_elements_from_surface_tree(renderer, &surf, loc_p, 1.0, 1.0, Kind::Unspecified);
    // DEBUG popup: il menu produce elementi? e dove? (inonda il log finche' il menu e' aperto: prendi le prime righe)
    println!("POPUP render loc={:?} n={} geo={:?}", loc_p, tree.len(), geo);
    elements.extend(tree.into_iter().map(LumejuRenderElement::Window));
}
let finestre: Vec<Window> = space.elements().cloned().collect();
for w in &finestre {
    if let Some(t) = w.toplevel() {
        let surf = t.wl_surface().clone();
        let loc_l = space.element_location(w).unwrap_or((100, 100).into());
        let loc_p = Point::from((loc_l.x, loc_l.y));
        let tree = render_elements_from_surface_tree(renderer, &surf, loc_p, 1.0, 1.0, Kind::Unspecified);
        elements.extend(tree.into_iter().map(LumejuRenderElement::Window));
        let bw = w.bbox().size.w.max(100);
        elements.push(barra_element(&mut *titlebar, &mut *titlebar_width, &*font, renderer, loc_l, bw));
    }
}
// Barre delle finestre arrotolate: solo barra, senza contenuto
for sh in shaded {
    elements.push(barra_element(&mut *titlebar, &mut *titlebar_width, &*font, renderer, sh.loc, sh.size.w.max(100)));
}

    elements
}

// Popup chiusi: toglierli da PopupManager e dalla nostra lista,
// altrimenti il menu morto continua a rubare i clic.
fn pulisci_popup(state: &mut State) {
    state.popups.cleanup();
    let prima = state.popup_list.len();
    let mut vivi = Vec::new();
    for p in &state.popup_list {
        if state.popups.find_popup(p.0.wl_surface()).is_some() {
            vivi.push((p.0.clone(), p.1));
        }
    }
    if vivi.len() != prima {
        println!("POPUP pulizia: {} -> {}", prima, vivi.len());
    }
    state.popup_list = vivi;
}

fn render(state: &mut State, frame_callback: bool) {
    pulisci_popup(state);
    // 0.4.4: bind() torna solo (), poi renderer()
    let Some(backend) = state.backend.as_mut() else { return };
    if let Err(e) = backend.bind() { eprintln!("ERRORE bind winit: {e:?}"); return; }
    // Eta' vera del backbuffer: con 0 il damage tracker ridisegna TUTTO lo schermo
    // (1280x800) a ogni frame, ed e' quella la lentezza. Con l'eta' giusta ridisegna
    // solo la riga di testo cambiata.
    let age = backend.buffer_age().unwrap_or(0);
    let renderer = backend.renderer();
    // NON uso space_render_elements: foot non manda set_window_geometry,
    // la Window ha geo 0x0 e Space scarta tutto -> 0 elementi.
    // Render diretto dall'albero: ogni Window -> suo toplevel surface + sottosuperfici.
    // Con Output a Flipped180 il contenuto ora esce dritto, non capovolto.
    let finestre: Vec<Window> = state.space.elements().cloned().collect();
    let elements = elementi(&state.space, &mut state.titlebar, &mut state.titlebar_width, &state.font, renderer, &state.shaded, &state.popup_list);
    let Some(damage) = state.damage.as_mut() else { return };
    match damage.render_output(renderer, age, &elements, [0.1, 0.1, 0.15, 1.0]) {
        Ok(_r) => {}
        Err(e) => println!("RENDER errore: {:?}", e),
    }
    let _ = backend.submit(None);
    // Frame callback: senza questo foot resta fermo al primo frame (nero)
    // e non ridisegna mai il prompt, nemmeno quando riceve i tasti.
    // Ma durante un trascinamento NON lo mando: il contenuto non e' cambiato,
    // basta riposizionare il buffer gia' disegnato. Mandarlo a ogni frame
    // fa ridipingere tutta la finestra a GTK/Qt a 60fps: la finestra resta
    // indietro e ondeggia come una barca.
    if frame_callback {
        let output = state.output.clone();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        for w in &finestre {
            w.send_frame(&output, now, Some(std::time::Duration::from_millis(16)), |_, _| Some(output.clone()));
        }
        // Frame callback anche ai menu: Qt non disegna il menu finche' non
        // riceve il primo frame callback. GTK disegna anche senza, Qt no.
        // Non e' un problema di "dietro": con n=0 il menu non esiste proprio.
        for (popup, _) in &state.popup_list {
            send_frames_surface_tree(
                popup.wl_surface(),
                &output,
                now,
                Some(std::time::Duration::from_millis(16)),
                |_, _| Some(output.clone()),
            );
        }
    }
}

fn main() {
    // Single-instance per utente: un solo Lumeju per volta
    // Lock in $XDG_RUNTIME_DIR, cosi ogni utente ha il suo e non si pestano i piedi
    // Se il processo muore, il pid dentro e morto e il prossimo avvio pulisce il lock da solo
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| format!("/run/user/{}", unsafe { libc_getuid() }));
    let lock_path = format!("{}/lumeju-compositor.lock", runtime);
    let _lock = match prende_lock(&lock_path) {
        Ok(f) => f,
        Err(msg) => { eprintln!("{}", msg); return; }
    };
    // La configurazione la carica State, da lumeju-common (predefiniti ->
    // ~/.config/lumeju/lumeju-common.conf -> lumeju-compositor.conf).
    println!("lumeju-compositor - Wayland passo 2: wl_compositor + xdg_shell + wl_shm");

    let mut display: Display<State> = match Display::new() {
        Ok(d) => d, Err(e) => { eprintln!("ERRORE creo Display: {e:?}"); return; }
    };
    let mut dh = display.handle();
    let mut seat_state = SeatState::new();
    let mut seat = seat_state.new_wl_seat(&dh, "lumeju-seat");
    // Senza capabilities foot scarta il seat come "too old"
    let _pointer = seat.add_pointer();
    let _keyboard = seat.add_keyboard(XkbConfig { layout: "it", ..XkbConfig::default() }, 200, 25).expect("tastiera seat");
    // wl_output: senza questo foot aspetta e non crea mai il Toplevel
    let output = Output::new("Lumeju-1".to_string(), PhysicalProperties { size: (300, 200).into(), subpixel: Subpixel::Unknown, make: "Lumeju".to_string(), model: "Lumeju-1".to_string() });
    output.change_current_state(Some(Mode { size: (1920, 1080).into(), refresh: 60000 }), Some(Transform::Flipped180), None, None);
    // Il global wl_output lo crea il backend: winit qui, DRM in session::avvia
    let _output_global = (!session::richiesta()).then(|| output.create_global::<State>(&dh));
    let mut event_loop_pre: EventLoop<'static, State> = match EventLoop::try_new() {
        Ok(l) => l, Err(e) => { eprintln!("ERRORE event loop: {e:?}"); return; }
    };
    let mut state = State {
        space: Space::default(),
        seat: seat.clone(),
        compositor: CompositorState::new::<State>(&dh),
        compositor_client_state: CompositorClientState::default(),
        xdg_shell: XdgShellState::new::<State>(&dh),
        popups: PopupManager::default(),
        popup_list: Vec::new(),
        decoration: XdgDecorationState::new::<State>(&dh),
        shm: ShmState::new::<State>(&dh, vec![Format::Argb8888, Format::Xrgb8888]),
        seat_state,
        output_manager: OutputManagerState::new(),
        data_device_state: DataDeviceState::new::<State>(&dh),
        output: output.clone(),
        backend: None,
        drm: None,
        cursor: MemoryRenderBuffer::new(Fourcc::Argb8888, (16, 16), 1, Transform::Normal, None),
        damage: None,
        titlebar: MemoryRenderBuffer::new(Fourcc::Argb8888, (800, TITLEBAR_H), 1, Transform::Normal, None),
        titlebar_width: 0,
        font: carica_font(),
        shaded: Vec::new(),
        maximized: None,
        moving: None,
        last_drag_render: None,
        last_title_click: None,
        cfg: common_config::load_compositor(),
    };
    // Senza map_output, space_render_elements torna 0 elementi anche se foot e mappato
    state.space.map_output(&output, (0, 0));

    let sessione_reale = session::richiesta();
    if sessione_reale {
        println!("Lumeju: sessione DRM (hardware reale)");
        if let Err(e) = session::avvia(&mut state, &event_loop_pre, &dh) {
            eprintln!("ERRORE avvio sessione DRM: {e:?}"); return;
        }
    }
    if !sessione_reale {
    // --- Backend video winit 0.4: init() senza argomenti ---
    let (mut backend, winit_loop) = match winit::init::<GlesRenderer>() {
        Ok(b) => b,
        Err(e) => { eprintln!("ERRORE init winit: {e:?}"); return; }
    };
    let size = backend.window_size();
    output.change_current_state(Some(Mode { size, refresh: 60000 }), Some(Transform::Flipped180), None, None);
    state.damage = Some(OutputDamageTracker::from_output(&output));
    state.backend = Some(backend);
    // WinitEventLoop come sorgente calloop: Redraw -> render, Resized -> aggiorna Output
    if let Err(e) = event_loop_pre.handle().insert_source(winit_loop, |ev, _, st: &mut State| {
        match ev {
            WinitEvent::Resized { size, .. } => {
                st.output.change_current_state(Some(Mode { size, refresh: 60000 }), None, None, None);
            }
            WinitEvent::Redraw => { segna_redraw(st, true); }
            WinitEvent::Input(ev) => { gestisci_input(st, ev); }
            WinitEvent::CloseRequested => { println!("Winit: chiusura richiesta"); std::process::exit(0); }
            _ => {}
        }
    }) {
        eprintln!("ERRORE insert_source winit: {e:?}"); return;
    }
    }
    // ListeningSocket grezzo: lo accetto io nel loop, con il DisplayHandle vero di main
    let listening = match ListeningSocket::bind_auto("wayland", 0..10) {
        Ok(s) => s, Err(e) => { eprintln!("ERRORE bind socket: {e:?}"); return; }
    };
    let socket_name = listening.socket_name().expect("socket senza nome").to_string_lossy().to_string();
    println!("WAYLAND_DISPLAY={}", socket_name);
    println!("Provalo da un altro TTY:");
    println!("  WAYLAND_DISPLAY={} XDG_RUNTIME_DIR=/run/user/$(id -u) foot", socket_name);
    println!("Resto in ascolto finche non mi fermi (Ctrl+C).");

    let mut event_loop = event_loop_pre;
    loop {
        let _ = event_loop.dispatch(Some(std::time::Duration::from_millis(5)), &mut state);
        // Fase 2: un solo render per giro di eventi, fuori dagli handler input
        if DIRTY.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let cb = DIRTY_CB.swap(false, std::sync::atomic::Ordering::SeqCst);
            render(&mut state, cb);
        }
        // Accetta i client in arrivo, se ce ne sono
        match listening.accept() {
            Ok(Some(stream)) => {
                println!("CLIENT collegato! creo il Client Wayland...");
                match dh.insert_client(stream, std::sync::Arc::new(())) {
                    Ok(_c) => println!("Client Wayland creato, ora mando i protocolli"),
                    Err(e) => eprintln!("ERRORE creo Client Wayland: {e:?}"),
                }
            }
            Ok(None) => {},
            Err(e) => {
                // WouldBlock = nessun client in attesa, normale
                use std::io::ErrorKind::*;
                if e.kind() != WouldBlock { eprintln!("ERRORE accept: {e:?}"); }
            }
        }
        if let Err(e) = display.dispatch_clients(&mut state) {
            eprintln!("ERRORE dispatch: {e:?}");
        }
        // Senza flush i globali (wl_compositor, xdg_shell, wl_output) restano in coda
        // e foot non li vede mai: dice "no compositor" e chiude con Broken pipe
        if let Err(e) = display.flush_clients() {
            eprintln!("ERRORE flush: {e:?}");
        }
    }
    println!("Passo Wayland 2 fermato.");
}
