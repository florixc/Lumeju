// lumeju-compositor - Passo Wayland 2 (fix): + SeatHandler + BufferHandler richiesti da xdg/shm
mod config;
mod decorations;

use config::Config;
use smithay::reexports::wayland_server::Display;
use smithay::wayland::socket::ListeningSocketSource;
use smithay::reexports::calloop::EventLoop;
use smithay::wayland::compositor::{CompositorState, CompositorHandler, CompositorClientState};
use smithay::wayland::shell::xdg::{XdgShellState, XdgShellHandler, ToplevelSurface, PopupSurface, PositionerState};
use smithay::wayland::shm::{ShmState, ShmHandler};
use smithay::wayland::buffer::BufferHandler;
use smithay::input::{SeatHandler, SeatState, Seat};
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
}

impl CompositorHandler for State {
    fn compositor_state(&mut self) -> &mut CompositorState { &mut self.compositor }
    fn client_compositor_state<'a>(&self, _client: &'a Client) -> &'a CompositorClientState {
        // State vive per tutta la durata del Display, quindi piu' a lungo di qualsiasi Client.
        // Il trait vuole un riferimento con lifetime del Client: allunghiamo in sicurezza.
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
    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {
        println!("POPUP nuovo");
    }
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

delegate_compositor!(State);
delegate_xdg_shell!(State);
delegate_shm!(State);
delegate_seat!(State);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.iter().find(|a| a.ends_with(".toml"))
        .cloned().unwrap_or_else(|| "lumeju/lumeju-compositor.toml".to_string());
    let _cfg = Config::load(&path);
    println!("lumeju-compositor - Wayland passo 2: wl_compositor + xdg_shell + wl_shm");

    let mut display: Display<State> = match Display::new() {
        Ok(d) => d,
        Err(e) => { eprintln!("ERRORE creo Display: {e:?}"); return; }
    };
    let dh = display.handle();
    let mut seat_state = SeatState::new();
    let _seat = seat_state.new_seat("lumeju-seat");
    let state = State {
        compositor: CompositorState::new::<State>(&dh),
        compositor_client_state: CompositorClientState::default(),
        xdg_shell: XdgShellState::new::<State>(&dh),
        shm: ShmState::new::<State>(&dh, vec![]),
        seat_state,
    };

    let socket = match ListeningSocketSource::new_auto() {
        Ok(s) => s, Err(e) => { eprintln!("ERRORE socket: {e:?}"); return; }
    };
    let socket_name = socket.socket_name().to_string_lossy().to_string();
    println!("WAYLAND_DISPLAY={}", socket_name);
    println!("Provalo da un altro TTY:");
    println!("  WAYLAND_DISPLAY={} XDG_RUNTIME_DIR=/run/user/$(id -u) foot", socket_name);
    println!("Resto in ascolto 30 secondi.");

    let mut event_loop: EventLoop<'static, State> = match EventLoop::try_new() {
        Ok(l) => l, Err(e) => { eprintln!("ERRORE event loop: {e:?}"); return; }
    };
    let handle = event_loop.handle();
    if let Err(e) = handle.insert_source(socket, move |_stream, _, _state| {
        println!("CLIENT collegato!");
    }) {
        eprintln!("ERRORE inserisco socket: {e:?}"); return;
    }
    let mut state = state;
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(30) {
        let _ = event_loop.dispatch(Some(std::time::Duration::from_millis(100)), &mut state);
        if let Err(e) = display.dispatch_clients(&mut state) {
            eprintln!("ERRORE dispatch: {e:?}");
        }
    }
    println!("Passo Wayland 2 finito.");
}
