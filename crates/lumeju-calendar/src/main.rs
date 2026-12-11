//! lumeju-calendar: calendario (wlr-layer-shell, livello overlay), disegnato con egui su wgpu.
//!
//! Si apre in basso a destra, a filo del bordo, sopra la barra. Due viste: mensile (orologio,
//! data, mese, ricorrenze del giorno scelto) e annuale (12 mesi che si adattano allo spazio,
//! con l'elenco delle festività). Si chiude con Esc, con la X, o quando perde il fuoco.
//! Programma a sé, come lumeju-menu: chi lo avvia (es. il pannello) non deve sapere altro.

mod cal;
mod country;
mod holidays;
mod icons;
mod layout;
mod state;
mod ui;

use std::num::NonZeroU32;
use std::time::Duration;

use cal::Date;
use chrono::{Datelike, Timelike};
use icons::IconLoader;
use lumeju_common::{config, config::CalendarConfig, i18n::Translator};
use lumeju_gfx::{Canvas, Gpu};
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
            protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface},
            Connection, QueueHandle,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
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
    shm::{Shm, ShmHandler},
};
use state::{Key, Outcome, State, View};

/// Data e ora locali.
fn now() -> (Date, (u32, u32, u32)) {
    let n = chrono::Local::now();
    (Date { y: n.year(), m: n.month(), d: n.day() }, (n.hour(), n.minute(), n.second()))
}

/// Tempo fino al prossimo secondo intero (l'orologio scatta senza sfarfallii).
fn until_next_second() -> Duration {
    let ms = u64::from(chrono::Local::now().timestamp_subsec_millis() % 1000);
    Duration::from_millis(1000 - ms).max(Duration::from_millis(30))
}

/// Ancoraggi della vista: la mensile sta in basso a destra, l'annuale occupa tutta l'altezza
/// libera lungo il bordo destro.
fn anchors(view: View) -> Anchor {
    match view {
        View::Month => Anchor::BOTTOM | Anchor::RIGHT,
        View::Year => Anchor::TOP | Anchor::BOTTOM | Anchor::RIGHT,
    }
}

fn main() {
    let stay = std::env::args().any(|a| a == "--stay" || a == "--pin");
    let cfg = config::load_calendar();
    let tr = Translator::load(&cfg.language);

    let nation = country::load(&cfg.calendar.country, &country::search_dirs(&cfg.calendar.dir));
    let first_weekday = if cfg.calendar.first_weekday.trim().eq_ignore_ascii_case("sunday") { 7 } else { 1 };
    let (today, time) = now();
    let mut st = State::new(today, time, first_weekday, nation.rules, cfg.calendar.month_width, cfg.calendar.year_width);

    let conn = Connection::connect_to_env().expect("impossibile collegarsi a Wayland");
    let (globals, event_queue) = registry_queue_init(&conn).expect("registro Wayland");
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh).expect("manca wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh)
        .expect("il compositore non offre wlr-layer-shell (serve labwc o simile)");
    let shm = Shm::bind(&globals, &qh).expect("manca wl_shm");

    let (w, h) = st.requested_size();
    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("lumeju-calendar"), None);
    // exclusive_zone 0: il compositore tiene conto della zona riservata dalla barra, quindi il
    // calendario sta sopra di essa. Se si sovrapponessero, `margin_y` = altezza della barra.
    layer.set_anchor(anchors(st.view));
    layer.set_size(w, h);
    layer.set_margin(0, cfg.calendar.margin_x, cfg.calendar.margin_y, 0);
    layer.set_exclusive_zone(0);
    // --stay: OnDemand, così le altre finestre restano usabili mentre il calendario
    // è aperto; senza: Exclusive, come prima.
    layer.set_keyboard_interactivity(if stay {
        KeyboardInteractivity::OnDemand
    } else {
        KeyboardInteractivity::Exclusive
    });
    layer.commit();
    // La prima dimensione vera arriva con la configure.
    st.relayout(w as f32, h.max(1) as f32);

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
        layer,
        gpu,
        canvas,
        icons,
        width: w,
        height: h,
        scale: 1,
        configured: false,
        awaiting_configure: false,
        waited_ticks: 0,
        exit: false,
        keyboard: None,
        pointer: None,
        kb_focus: false,
        stay,
    };

    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("ciclo di eventi");
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue).insert(handle.clone()).expect("sorgente Wayland");
    // Orologio: un ridisegno al secondo, allineato al secondo intero.
    handle
        .insert_source(Timer::from_duration(until_next_second()), |_, _, app| {
            app.tick();
            TimeoutAction::ToDuration(until_next_second())
        })
        .expect("timer dell'orologio");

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
    cfg: CalendarConfig,
    tr: Translator,
    st: State,
    layer: LayerSurface,
    gpu: Gpu,
    canvas: Canvas,
    icons: IconLoader,
    /// Dimensioni in pixel logici.
    width: u32,
    height: u32,
    scale: i32,
    configured: bool,
    /// Si è chiesto un cambio di vista: finché il compositore non risponde non si disegna.
    awaiting_configure: bool,
    waited_ticks: u32,
    exit: bool,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    /// Il calendario ha ricevuto il fuoco della tastiera almeno una volta.
    kb_focus: bool,
    /// `--stay`: non chiudersi quando perde il fuoco.
    stay: bool,
}

impl App {
    fn redraw(&mut self) {
        if !self.configured || self.awaiting_configure {
            return;
        }
        let scale = self.scale;
        self.layer.wl_surface().set_buffer_scale(scale);
        let (st, cfg, tr, icons) = (&self.st, &self.cfg, &self.tr, &mut self.icons);
        self.canvas.draw(&self.gpu, self.width, self.height, scale as f32, cfg.colors.menu_bg, |ui| {
            ui::draw(ui, st, cfg, tr, icons, scale as f32)
        });
    }

    /// Scatta ogni secondo: aggiorna ora e data e ridisegna.
    fn tick(&mut self) {
        let (today, time) = now();
        self.st.set_now(today, time);
        if self.awaiting_configure {
            // Se il compositore non ha risposto al cambio di dimensioni (stessa misura di prima),
            // dopo due secondi si va avanti con quelle che abbiamo.
            self.waited_ticks += 1;
            if self.waited_ticks >= 2 {
                self.awaiting_configure = false;
                self.st.relayout(self.width as f32, self.height as f32);
            }
        }
        self.redraw();
    }

    /// Chiede al compositore le dimensioni e gli ancoraggi della vista corrente.
    fn apply_view(&mut self) {
        let (w, h) = self.st.requested_size();
        self.layer.set_anchor(anchors(self.st.view));
        self.layer.set_size(w, h);
        self.layer.commit();
        self.awaiting_configure = true;
        self.waited_ticks = 0;
    }

    fn apply(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::None => {}
            Outcome::Redraw => self.redraw(),
            Outcome::Close => self.exit = true,
            Outcome::ViewChanged => self.apply_view(),
        }
    }

    fn on_key(&mut self, event: KeyEvent) {
        let k = event.keysym;
        let key = if k == Keysym::Escape {
            Key::Escape
        } else if k == Keysym::Left {
            Key::Left
        } else if k == Keysym::Right {
            Key::Right
        } else if k == Keysym::Up {
            Key::Up
        } else if k == Keysym::Down {
            Key::Down
        } else if k == Keysym::Page_Up {
            Key::PageUp
        } else if k == Keysym::Page_Down {
            Key::PageDown
        } else if k == Keysym::Home {
            Key::Home
        } else if k == Keysym::Return || k == Keysym::KP_Enter {
            Key::Enter
        } else if k == Keysym::BackSpace {
            Key::Backspace
        } else {
            Key::Other
        };
        let outcome = if key != Key::Other {
            self.st.key(key)
        } else {
            // testo digitato: nella vista annuale le cifre scrivono l'anno
            match event.utf8 {
                Some(t) => self.st.text(&t),
                None => Outcome::None,
            }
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
        // Una dimensione a 0 vuol dire "scegli tu": si tiene quella che c'era.
        self.width = NonZeroU32::new(configure.new_size.0).map_or(self.width, NonZeroU32::get);
        self.height = NonZeroU32::new(configure.new_size.1).map_or(self.height, NonZeroU32::get);
        self.st.relayout(self.width as f32, self.height as f32);
        self.configured = true;
        self.awaiting_configure = false;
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
        // Come il menu: se il fuoco passa altrove, il calendario si chiude.
        // --stay: resta aperto, lo chiudono X / Esc / secondo clic sull'orologio.
        if self.kb_focus && !self.stay {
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

    fn update_modifiers(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_keyboard::WlKeyboard, _: u32, _: Modifiers, _: RawModifiers, _: u32) {}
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
                PointerEventKind::Press { button, .. } if button == BTN_LEFT => self.st.press(x, y),
                PointerEventKind::Release { button, .. } if button == BTN_LEFT => self.st.release(x, y),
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
