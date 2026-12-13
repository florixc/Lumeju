// lumeju-compositor - Passo Wayland 2 (fix8): ListeningSocket grezzo + accept manuale
// La ListeningSocketSource di Smithay non passa il DisplayHandle, quindi faccio accept io.
mod config;
mod decorations;

use config::Config;
use smithay::reexports::wayland_server::{Display, ListeningSocket};
use smithay::reexports::calloop::EventLoop;
use smithay::wayland::compositor::{CompositorState, CompositorHandler, CompositorClientState};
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

struct State {
    compositor: CompositorState,
    compositor_client_state: CompositorClientState,
    xdg_shell: XdgShellState,
    shm: ShmState,
    seat_state: SeatState<Self>,
    output_manager: OutputManagerState,
    data_device_state: DataDeviceState,
}

impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState { &mut self.compositor }
    fn client_compositor_state<'a>(&self, _client: &'a Client) -> &'a CompositorClientState {
        unsafe { &*( &self.compositor_client_state as *const CompositorClientState ) }
    }
    fn commit(&mut self, _surface: &WlSurface) {
        println!("COMMIT superficie - il client ha disegnato un frame!");
    }
}
impl XdgShellHandler for State {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState { &mut self.xdg_shell }
    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        println!("TOPLEVEL nuovo!");
        let _ = surface.send_configure();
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
    output.change_current_state(Some(Mode { size: (1920, 1080).into(), refresh: 60000 }), None, None, None);
    let _output_global = output.create_global::<State>(&dh);
    let mut state = State {
        compositor: CompositorState::new::<State>(&dh),
        compositor_client_state: CompositorClientState::default(),
        xdg_shell: XdgShellState::new::<State>(&dh),
        shm: ShmState::new::<State>(&dh, vec![Format::Argb8888, Format::Xrgb8888]),
        seat_state,
        output_manager: OutputManagerState::new(),
        data_device_state: DataDeviceState::new::<State>(&dh),
    };

    // ListeningSocket grezzo: lo accetto io nel loop, con il DisplayHandle vero di main
    let listening = match ListeningSocket::bind_auto("wayland", 0..10) {
        Ok(s) => s, Err(e) => { eprintln!("ERRORE bind socket: {e:?}"); return; }
    };
    let socket_name = listening.socket_name().expect("socket senza nome").to_string_lossy().to_string();
    println!("WAYLAND_DISPLAY={}", socket_name);
    println!("Provalo da un altro TTY:");
    println!("  WAYLAND_DISPLAY={} XDG_RUNTIME_DIR=/run/user/$(id -u) foot", socket_name);
    println!("Resto in ascolto finche non mi fermi (Ctrl+C).");

    let mut event_loop: EventLoop<'static, State> = match EventLoop::try_new() {
        Ok(l) => l, Err(e) => { eprintln!("ERRORE event loop: {e:?}"); return; }
    };
    loop {
        let _ = event_loop.dispatch(Some(std::time::Duration::from_millis(50)), &mut state);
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
