// lumeju-compositor - Passo Wayland 2 (fix8): ListeningSocket grezzo + accept manuale
// La ListeningSocketSource di Smithay non passa il DisplayHandle, quindi faccio accept io.
mod config;
mod decorations;

use config::Config;
use smithay::reexports::wayland_server::{Display, ListeningSocket};
use smithay::reexports::calloop::EventLoop;
use smithay::wayland::compositor::{CompositorState, CompositorHandler, CompositorClientState};
use smithay::backend::renderer::utils::on_commit_buffer_handler;
use smithay::wayland::shell::xdg::{XdgShellState, XdgShellHandler, ToplevelSurface, PopupSurface, PositionerState};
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
use smithay::utils::Serial;
use smithay::reexports::wayland_server::protocol::wl_seat::WlSeat;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::Client;
use smithay::backend::renderer::{gles::GlesRenderer, Bind, Frame, Renderer, damage::OutputDamageTracker};
use smithay::backend::winit::{self, WinitEvent, WinitGraphicsBackend, WinitInput};
use smithay::backend::input::{InputEvent, KeyboardKeyEvent, PointerButtonEvent, ButtonState, Event, AbsolutePositionEvent};
use smithay::input::keyboard::FilterResult;
use smithay::utils::SERIAL_COUNTER;
use smithay::desktop::WindowSurfaceType;
use smithay::desktop::{Space, Window, LayerSurface};
use smithay::backend::renderer::element::surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement};
use smithay::backend::renderer::{ImportAll, ImportMem};
use smithay::backend::renderer::element::{render_elements, solid::{SolidColorBuffer, SolidColorRenderElement}};
use smithay::backend::renderer::element::Kind;
use smithay::output::Output as SmithayOutput;
use smithay::utils::{Logical, Point, Rectangle, Size, Transform, Scale};
use smithay::input::keyboard::KeyboardHandle;
use smithay::input::pointer::{CursorImageStatus, PointerHandle, MotionEvent, ButtonEvent};
use smithay::reexports::calloop::generic::Generic;
use smithay::wayland::compositor::{with_states, with_surface_tree_downward, TraversalAction};
use smithay::desktop::space::SpaceElement;

// Elementi renderizzabili: superficie Wayland + barra titolo a tinta piena
render_elements! {
    pub LumejuRenderElement<R> where R: ImportAll + ImportMem;
    Window = WaylandSurfaceRenderElement<R>,
    Solid = SolidColorRenderElement,
}

// Decorazione Lumeju: barra titolo 28px sopra la finestra, X di 28px a destra.
// Per ora solo la barra colorata, senza testo: foot disegna ancora la sua barra
// (CSD), quindi se ne vedranno due. Al prossimo passo implementiamo il protocollo
// decorazioni cosi' foot toglie la sua.
const TITLEBAR_H: i32 = 28;
const CLOSE_BTN_W: i32 = 28;
const TITLEBAR_COLOR: [f32; 4] = [0.16, 0.16, 0.20, 1.0];

struct State {
    space: Space<Window>,
    seat: Seat<Self>,
    compositor: CompositorState,
    compositor_client_state: CompositorClientState,
    xdg_shell: XdgShellState,
    shm: ShmState,
    seat_state: SeatState<Self>,
    output_manager: OutputManagerState,
    data_device_state: DataDeviceState,
    output: Output,
    backend: Option<WinitGraphicsBackend<GlesRenderer>>,
    damage: Option<OutputDamageTracker>,
    // Buffer della barra titolo: uno solo, lo ridimensiono a ogni render.
    // Stesso Id a ogni frame, cosi' il damage tracker non ridisegna la barra sempre.
    titlebar: SolidColorBuffer,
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
        // foot ha disegnato: trova la sua Window e chiedi il redraw, solo lei
        for w in self.space.elements().cloned().collect::<Vec<_>>() {
            if w.toplevel().map(|t| t.wl_surface() == surface).unwrap_or(false) {
                w.on_commit();
            }
        }
        // Render solo qui: foot ha disegnato davvero, non a ogni evento Winit
        render(self);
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
    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) { println!("POPUP nuovo"); }
    fn reposition_request(&mut self, _surface: PopupSurface, _positioner: PositionerState, _token: u32) {}
    fn move_request(&mut self, _surface: ToplevelSurface, _seat: WlSeat, _serial: Serial) {}
    fn resize_request(&mut self, _surface: ToplevelSurface, _seat: WlSeat, _serial: Serial, _edges: ResizeEdge) {}
    fn grab(&mut self, _surface: PopupSurface, _seat: WlSeat, _serial: Serial) {}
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
fn superficie_sotto(state: &State, loc: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
    state.space.element_under(loc).and_then(|(window, window_loc)| {
        window.surface_under(loc - window_loc.to_f64(), WindowSurfaceType::ALL)
            .map(|(surface, surface_loc)| (surface, (window_loc + surface_loc).to_f64()))
    })
}

// Eventi da winit (finestra Labwc) -> seat Lumeju -> client foot
fn gestisci_input(state: &mut State, ev: InputEvent<WinitInput>) {
    match ev {
        InputEvent::Keyboard { event } => {
            let serial = SERIAL_COUNTER.next_serial();
            if let Some(kb) = state.seat.get_keyboard() {
                kb.input(state, event.key_code(), event.state(), serial, event.time() as u32, |_, _, _| FilterResult::<()>::Forward);
            }
        }
        InputEvent::PointerMotionAbsolute { event } => {
            let serial = SERIAL_COUNTER.next_serial();
            // position() e in Raw, il compositor ragiona in Logical (scala 1:1 qui)
            let loc: Point<f64, Logical> = Point::from((event.position().x, event.position().y));
            let focus = superficie_sotto(state, loc);
            if let Some(pointer) = state.seat.get_pointer() {
                let motion = MotionEvent { location: loc, serial, time: event.time() as u32 };
                pointer.motion(state, focus, &motion);
            }
        }
        InputEvent::PointerButton { event } => {
            let serial = SERIAL_COUNTER.next_serial();
            // Click-to-focus: la tastiera va alla superficie sotto il cursore
            if event.state() == ButtonState::Pressed {
                if let Some(pointer) = state.seat.get_pointer() {
                    let loc = pointer.current_location();
                    // X della decorazione Lumeju: 28px a destra della barra titolo.
                    // Se il click e' li', chiudo la finestra e non mando niente a foot.
                    let mut chiusa = false;
                    for w in state.space.elements().cloned().collect::<Vec<_>>() {
                        let wloc = state.space.element_location(&w).unwrap_or((100, 100).into());
                        let bw = w.bbox().size.w.max(100);
                        let btn = Rectangle::new(
                            Point::from((wloc.x + bw - CLOSE_BTN_W, wloc.y - TITLEBAR_H)),
                            Size::from((CLOSE_BTN_W, TITLEBAR_H)),
                        );
                        if btn.contains(loc.to_i32_round()) {
                            if let Some(t) = w.toplevel() { let _ = t.send_close(); }
                            state.space.unmap_elem(&w);
                            chiusa = true;
                            break;
                        }
                    }
                    if chiusa { return; }
                    match superficie_sotto(state, loc) {
                        Some((surface, _)) => {
                            if let Some(kb) = state.seat.get_keyboard() {
                                kb.set_focus(state, Some(surface), serial);
                            }
                        }
                        None => {}
                    }
                }
            }
            if let Some(pointer) = state.seat.get_pointer() {
                // ButtonEvent vuole il codice evdev u32, non l'enum MouseButton
                let btn = ButtonEvent { button: event.button_code(), state: event.state(), serial, time: event.time() as u32 };
                pointer.button(state, &btn);
            }
        }
        _ => {}
    }
}

fn render(state: &mut State) {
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
    let mut elements: Vec<LumejuRenderElement<GlesRenderer>> = Vec::new();
    for w in state.space.elements() {
        if let Some(t) = w.toplevel() {
            let surf = t.wl_surface().clone();
            let loc_l = state.space.element_location(w).unwrap_or((100, 100).into());
            let loc_p = Point::from((loc_l.x, loc_l.y));
            let tree = render_elements_from_surface_tree(renderer, &surf, loc_p, 1.0, 1.0, Kind::Unspecified);
            elements.extend(tree.into_iter().map(LumejuRenderElement::Window));
            // Barra titolo Lumeju sopra la finestra, larga quanto la finestra
            let bw = w.bbox().size.w.max(100);
            state.titlebar.update((bw, TITLEBAR_H), TITLEBAR_COLOR);
            let bar_loc = Point::from((loc_l.x, loc_l.y - TITLEBAR_H));
            elements.push(LumejuRenderElement::Solid(SolidColorRenderElement::from_buffer(
                &state.titlebar, bar_loc, 1.0, 1.0, Kind::Unspecified,
            )));
        }
    }
    let Some(damage) = state.damage.as_mut() else { return };
    match damage.render_output(renderer, age, &elements, [0.1, 0.1, 0.15, 1.0]) {
        Ok(_r) => {}
        Err(e) => println!("RENDER errore: {:?}", e),
    }
    let _ = backend.submit(None);
    // Frame callback: senza questo foot resta fermo al primo frame (nero)
    // e non ridisegna mai il prompt, nemmeno quando riceve i tasti.
    let output = state.output.clone();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    for w in state.space.elements() {
        w.send_frame(&output, now, Some(std::time::Duration::from_millis(16)), |_, _| Some(output.clone()));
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
    let args: Vec<String> = std::env::args().collect();
    let path = args.iter().find(|a| a.ends_with(".toml"))
        .cloned().unwrap_or_else(|| "lumeju/lumeju-compositor.toml".to_string());
    let _cfg = Config::load(&path);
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
    let _output_global = output.create_global::<State>(&dh);
    let mut event_loop_pre: EventLoop<'static, State> = match EventLoop::try_new() {
        Ok(l) => l, Err(e) => { eprintln!("ERRORE event loop: {e:?}"); return; }
    };
    let mut state = State {
        space: Space::default(),
        seat: seat.clone(),
        compositor: CompositorState::new::<State>(&dh),
        compositor_client_state: CompositorClientState::default(),
        xdg_shell: XdgShellState::new::<State>(&dh),
        shm: ShmState::new::<State>(&dh, vec![Format::Argb8888, Format::Xrgb8888]),
        seat_state,
        output_manager: OutputManagerState::new(),
        data_device_state: DataDeviceState::new::<State>(&dh),
        output: output.clone(),
        backend: None,
        damage: None,
        titlebar: SolidColorBuffer::new((800, TITLEBAR_H), TITLEBAR_COLOR),
    };
    // Senza map_output, space_render_elements torna 0 elementi anche se foot e mappato
    state.space.map_output(&output, (0, 0));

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
            WinitEvent::Redraw => { render(st); }
            WinitEvent::Input(ev) => { gestisci_input(st, ev); }
            WinitEvent::CloseRequested => { println!("Winit: chiusura richiesta"); std::process::exit(0); }
            _ => {}
        }
    }) {
        eprintln!("ERRORE insert_source winit: {e:?}"); return;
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
