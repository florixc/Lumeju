//! lumeju-menu: menu applicazioni (wlr-layer-shell, livello overlay), disegnato con egui su wgpu.
//!
//! Colonna di sinistra: utente, albero delle categorie (o i risultati della ricerca), campo di
//! ricerca. Colonna di destra: griglia dei preferiti (quadratini uguali, trascinabili).
//! Si chiude con Esc, scegliendo un'applicazione, o quando perde il fuoco della tastiera.
//! Programma a sé, come fuzzel: chi lo avvia (es. il pannello) non deve sapere altro.

mod apps;
mod desktop;
mod favorites;
mod icons;
mod layout;
mod search;
mod shortcut;
mod state;
mod ui;

use std::num::NonZeroU32;
use std::time::Duration;

use apps::Category;
use favorites::{Fav, Favorites};
use icons::IconLoader;
use layout::Dims;
use lumeju_common::{
    config::{self, expand_tilde, MenuConfig},
    i18n::Translator,
};
use lumeju_gfx::{Canvas, Gpu};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::EventLoop,
        calloop_wayland_source::WaylandSource,
        client::{
            globals::registry_queue_init,
            protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface},
            Connection, QueueHandle,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler, BTN_LEFT, BTN_RIGHT},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
    shm::{Shm, ShmHandler},
};
use state::{Button, Key, Outcome, State};
use ui::UserView;

/// Lingua per i file .desktop, nel formato POSIX ("it_IT.UTF-8").
fn desktop_locale(cfg: &MenuConfig) -> String {
    if cfg.language.locale == "auto" {
        desktop::env_locale()
    } else {
        cfg.language.locale.replace('-', "_")
    }
}

/// Foto dell'utente: quella in configurazione, poi ~/.face, poi AccountsService.
fn find_avatar(cfg: &MenuConfig, user: &str) -> Option<String> {
    let mut candidates = Vec::new();
    if !cfg.user.avatar.trim().is_empty() {
        candidates.push(expand_tilde(cfg.user.avatar.trim()));
    }
    candidates.push(expand_tilde("~/.face"));
    candidates.push(expand_tilde("~/.face.icon"));
    candidates.push(std::path::PathBuf::from(format!("/var/lib/AccountsService/icons/{user}")));
    candidates.into_iter().find(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned())
}

fn main() {
    let cfg = config::load_menu();
    let tr = Translator::load(&cfg.language);
    let locale = desktop_locale(&cfg);
    let current_desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();

    let apps = apps::scan(&apps::data_dirs(), &locale, &current_desktop);

    // Categorie in ordine alfabetico (per nome tradotto), "Altro" sempre in fondo.
    let mut order: Vec<Category> = Category::ALL.to_vec();
    order.sort_by_cached_key(|c| (*c == Category::Other, tr.tr(&format!("menu-cat-{}", c.id())).to_lowercase()));

    let dims = Dims::new(cfg.grid.cols, cfg.grid.rows, cfg.grid.tile, cfg.grid.gap, cfg.window.left_width);
    // Le celle senza `link` sono vuote: basta non metterle in elenco.
    let favs = Favorites::new(
        dims.cols,
        dims.rows,
        cfg.favorites
            .iter()
            .filter_map(|f| f.link.clone().filter(|l| !l.trim().is_empty()).map(|link| Fav { x: f.x, y: f.y, link }))
            .collect(),
    );
    let mut st = State::new(apps, &order, favs, dims, locale, Some(config::menu_conf_path()));
    st.desktop_dir = shortcut::desktop_dir();

    let user_name = std::env::var("USER").or_else(|_| std::env::var("LOGNAME")).unwrap_or_else(|_| "user".into());
    let user = UserView { avatar: find_avatar(&cfg, &user_name), name: user_name };

    let conn = Connection::connect_to_env().expect("impossibile collegarsi a Wayland");
    let (globals, event_queue) = registry_queue_init(&conn).expect("registro Wayland");
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh).expect("manca wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh)
        .expect("il compositor non offre wlr-layer-shell (serve labwc o simile)");
    let shm = Shm::bind(&globals, &qh).expect("manca wl_shm");

    let (w, h) = st.dims.natural_size();
    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("lumeju-menu"), None);
    // In basso a sinistra, sopra la barra: con exclusive_zone 0 il compositore tiene conto
    // della zona riservata dalla barra. Se si sovrapponessero, `margin_y` = altezza della barra.
    layer.set_anchor(Anchor::BOTTOM | Anchor::LEFT);
    layer.set_size(w, h);
    layer.set_margin(0, 0, cfg.window.margin_y, cfg.window.margin_x);
    layer.set_exclusive_zone(0);
    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    layer.commit();

    let (gpu, first_surface) = Gpu::new(&conn, layer.wl_surface());
    let canvas = Canvas::new(&gpu, first_surface);
    let icons = IconLoader::new(&cfg.icons);

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        seat_state: SeatState::new(&globals, &qh),
        shm,
        cfg,
        tr,
        st,
        user,
        layer,
        gpu,
        canvas,
        icons,
        width: w,
        height: h,
        scale: 1,
        configured: false,
        exit: false,
        keyboard: None,
        pointer: None,
        kb_focus: false,
        ctrl_or_alt: false,
        last_scan: std::time::Instant::now(),
    };

    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("ciclo di eventi");
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue)
        .insert(handle.clone())
        .expect("sorgente Wayland");
    {
        use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
        let secs = app.cfg.menu.rescan_secs;
        if secs > 0 {
            let _ = handle.insert_source(Timer::from_duration(Duration::from_secs(secs)), |_, _, app| { app.rescan(); TimeoutAction::ToDuration(Duration::from_secs(app.cfg.menu.rescan_secs.max(1))) });
        }
    }
    while !app.exit {
        event_loop.dispatch(None, &mut app).expect("errore nel ciclo di eventi");
    }
    // La superficie wgpu va distrutta prima di quella Wayland.
    drop(app.canvas);
    drop(app.layer);
}

struct App {
    registry_state: RegistryState,
    output_state: OutputState,
    seat_state: SeatState,
    shm: Shm,
    cfg: MenuConfig,
    tr: Translator,
    st: State,
    user: UserView,
    layer: LayerSurface,
    gpu: Gpu,
    canvas: Canvas,
    icons: IconLoader,
    /// Dimensioni in pixel logici.
    width: u32,
    height: u32,
    scale: i32,
    configured: bool,
    exit: bool,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    /// Il menu ha ricevuto il fuoco della tastiera almeno una volta.
    kb_focus: bool,
    /// Ctrl o Alt premuti: i tasti non diventano testo da cercare.
    ctrl_or_alt: bool,
    last_scan: std::time::Instant,
}

impl App {
    fn redraw(&mut self) {
        if !self.configured {
            return;
        }
        let scale = self.scale;
        self.layer.wl_surface().set_buffer_scale(scale);
        let (st, cfg, tr, icons, user) = (&self.st, &self.cfg, &self.tr, &mut self.icons, &self.user);
        self.canvas.draw(&self.gpu, self.width, self.height, scale as f32, cfg.colors.menu_bg, |ui| {
            ui::draw(ui, st, cfg, tr, icons, user, scale as f32)
        });
    }

    fn apply(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::None => {}
            Outcome::Redraw => self.redraw(),
            Outcome::Close => self.exit = true,
            Outcome::Launch(entry) => {
                if let Err(e) = desktop::spawn(&entry, &self.cfg.launch.terminal) {
                    eprintln!("lumeju-menu: impossibile avviare '{}': {e}", entry.name);
                }
                self.exit = true;
            }
        }
    }

    fn rescan(&mut self) {
        let locale = if self.cfg.language.locale == "auto" { crate::desktop::env_locale() } else { self.cfg.language.locale.replace('-', "_") };
        let current = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let apps = crate::apps::scan(&crate::apps::data_dirs(), &locale, &current);
        let before = self.st.apps.len();
        self.st.replace_apps(apps);
        if self.st.apps.len() != before { self.redraw(); }
        self.last_scan = std::time::Instant::now();
    }

    fn on_key(&mut self, event: KeyEvent) {
        let k = event.keysym;
        let key = if k == Keysym::Escape {
            Key::Escape
        } else if k == Keysym::Return || k == Keysym::KP_Enter {
            Key::Enter
        } else if k == Keysym::Up {
            Key::Up
        } else if k == Keysym::Down {
            Key::Down
        } else if k == Keysym::Page_Up {
            Key::PageUp
        } else if k == Keysym::Page_Down {
            Key::PageDown
        } else if k == Keysym::BackSpace {
            Key::Backspace
        } else {
            Key::Other
        };
        let outcome = if key != Key::Other {
            self.st.key(key)
        } else if !self.ctrl_or_alt {
            match event.utf8 {
                Some(t) => self.st.text(&t),
                None => Outcome::None,
            }
        } else {
            Outcome::None
        };
        self.apply(outcome);
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, new_factor: i32) {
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
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, configure: LayerSurfaceConfigure, _: u32) {
        self.width = NonZeroU32::new(configure.new_size.0).map_or(self.width, NonZeroU32::get);
        self.height = NonZeroU32::new(configure.new_size.1).map_or(self.height, NonZeroU32::get);
        self.st.relayout(self.width as f32, self.height as f32);
        self.configured = true;
        self.redraw();
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = self.seat_state.get_keyboard(qh, &seat, None).ok();
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
    }

    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Keyboard {
            if let Some(k) = self.keyboard.take() {
                k.release();
            }
        }
        if capability == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for App {
    fn enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32, _: &[u32], _: &[Keysym]) {
        self.kb_focus = true;
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: &wl_surface::WlSurface, _: u32) {
        // Come fuzzel: se il fuoco passa altrove, il menu si chiude.
        if self.kb_focus {
            self.exit = true;
        }
    }

    fn press_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.on_key(event);
    }

    fn repeat_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, event: KeyEvent) {
        self.on_key(event);
    }

    fn release_key(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: KeyEvent) {}

    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, modifiers: Modifiers, _: RawModifiers, _: u32) {
        self.ctrl_or_alt = modifiers.ctrl || modifiers.alt;
    }
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            if self.layer.wl_surface() != &event.surface {
                continue;
            }
            let (x, y) = (event.position.0 as f32, event.position.1 as f32);
            let outcome = match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => self.st.motion(x, y),
                PointerEventKind::Leave { .. } => self.st.leave(),
                PointerEventKind::Press { button, .. } if button == BTN_LEFT => self.st.press(x, y, Button::Left),
                PointerEventKind::Press { button, .. } if button == BTN_RIGHT => self.st.press(x, y, Button::Right),
                PointerEventKind::Release { button, .. } if button == BTN_LEFT => self.st.release(x, y, Button::Left),
                PointerEventKind::Axis { ref vertical, .. } => {
                    let dy = if vertical.absolute != 0.0 { vertical.absolute } else { vertical.discrete as f64 * 30.0 };
                    self.st.scroll_by(dy as f32)
                }
                _ => Outcome::None,
            };
            self.apply(outcome);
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
