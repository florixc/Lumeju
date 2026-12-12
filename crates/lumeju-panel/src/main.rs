//! lumeju-panel v0.3: barra in basso (wlr-layer-shell) disegnata con egui su wgpu.
//! Un pulsante per ogni finestra aperta, orologio, icone di Start e Mostra desktop.
//! Clic sinistro su un pulsante: porta in primo piano / riduce a icona.
//! Clic destro su un pulsante: menu (Ripristina o Riduci a icona, Chiudi).
//! Clic su Mostra desktop: riduce tutte le finestre, un secondo clic le ripristina.

mod bar;
mod hybrid;
mod popup_titles;
mod icons;
mod layout;
mod menu;
mod quick;
mod shield;
mod toplevels;

use std::num::NonZeroU32;
use std::time::Duration;

use bar::{ClockText, TrayView, WindowView};
use hybrid::HybridState;
use chrono::Timelike;
use egui::Pos2;
use icons::IconLoader;
use layout::Target;
use lumeju_common::{
    config::{self, PanelConfig},
    i18n::Translator,
};
use menu::{Menu, MenuAction, MenuItem};
use quick::{Quick, QuickMsg};
use shield::Shield;
use lumeju_gfx::{Canvas, Gpu};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Surface},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            channel::{self, Event as ChannelEvent},
            signals::{Signal, Signals},
            timer::{TimeoutAction, Timer},
            EventLoop,
        },
        calloop_wayland_source::WaylandSource,
        client::{
            globals::registry_queue_init,
            protocol::{wl_output, wl_pointer, wl_seat, wl_surface},
            Connection, QueueHandle,
        },
        protocols::xdg::shell::client::xdg_positioner,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        pointer::{PointerEvent, PointerEventKind, PointerHandler, BTN_LEFT, BTN_RIGHT},
        Capability, SeatHandler, SeatState,
    },
    shm::{Shm, ShmHandler},
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        xdg::{
            popup::{Popup, PopupConfigure, PopupHandler},
            window::{Window as XdgWindow, WindowConfigure, WindowHandler},
            XdgPositioner, XdgShell,
        },
        WaylandSurface,
    },
};
use toplevels::Window;
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::ZwlrForeignToplevelHandleV1,
    zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1,
};

/// Tempo fino all'inizio del prossimo minuto (per aggiornare l'orologio).
fn until_next_minute() -> Duration {
    let secs = 60 - chrono::Local::now().second().min(59);
    Duration::from_secs(secs as u64).max(Duration::from_secs(1))
}

fn main() {
    // SIGUSR1 = "rileggi la configurazione". Va bloccato PRIMA di creare altri thread
    // (la scheda grafica ne avvia), altrimenti il segnale potrebbe terminare il programma.
    let sigusr1 = Signals::new(&[Signal::SIGUSR1]).expect("segnale SIGUSR1");

    let cfg = config::load_panel();
    let height = cfg.panel.height;
    let tr = Translator::load(&cfg.language);
    let (quick_tx, quick_rx) = channel::channel::<QuickMsg>();
    let (menu_tx, menu_rx) = channel::channel::<u32>();
    let (calendar_tx, calendar_rx) = channel::channel::<u32>();

    let conn = Connection::connect_to_env().expect("impossibile collegarsi a Wayland");
    let (globals, event_queue) = registry_queue_init(&conn).expect("registro Wayland");
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh).expect("manca wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh)
        .expect("il compositor non offre wlr-layer-shell (serve labwc o simile)");
    let xdg_shell = XdgShell::bind(&globals, &qh).expect("manca xdg_wm_base");
    let shm = Shm::bind(&globals, &qh).expect("manca wl_shm");

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Top, Some("lumeju-panel"), None);
    layer.set_anchor(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    // Larghezza 0 = tutta quella disponibile; altezza fissa in pixel logici.
    layer.set_size(0, height);
    layer.set_exclusive_zone(height as i32);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.commit();

    let (gpu, first_surface) = Gpu::new(&conn, layer.wl_surface());
    let bar = Canvas::new(&gpu, first_surface);
    let icons = IconLoader::new(&cfg.icons);

    // Elenco finestre (wlr-foreign-toplevel-management). Se il compositor non
    // lo offre la barra parte lo stesso, ma senza finestre.
    let toplevel_manager = globals
        .bind::<ZwlrForeignToplevelManagerV1, _, _>(&qh, 1..=3, ())
        .map_err(|e| eprintln!("lumeju-panel: niente wlr-foreign-toplevel-management: {e}"))
        .ok();

    let panel_mode = cfg.panel.mode;
    let mut app = App {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        seat_state: SeatState::new(&globals, &qh),
        compositor,
        xdg_shell,
        shm,
        layer_shell,
        qh: qh.clone(),
        cfg,
        tr,
        layer,
        gpu,
        bar,
        icons,
        width: 1,
        height,
        scale: 1,
        configured: false,
        exit: false,
        windows: Vec::new(),
        hybrid: HybridState::new(panel_mode),
        _toplevel_manager: toplevel_manager,
        seat: None,
        pointer: None,
        pointer_pos: None,
        hover: None,
        menu: None,
        quick: None,
        quick_tx,
        desktop_hidden: None,
        menu_pid: None,
        menu_tx,
        calendar_pid: None,
        calendar_tx,
        shield: None,
        pending_menu: None,
        tray: Vec::new(),
        tray_mtime: None,
        popup_for: None,
    };

    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("ciclo di eventi");
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue)
        .insert(handle.clone())
        .expect("sorgente Wayland");
    // pkill -USR1 lumeju-panel: rilegge i file .conf senza riavviare la barra.
    handle
        .insert_source(sigusr1, |_, _, app| app.reload())
        .expect("sorgente SIGUSR1");
    // Il menu applicazioni è finito (scelta, Esc, o chiuso da Start): toglie lo scudo.
    handle
        .insert_source(menu_rx, |event, _, app| {
            if let ChannelEvent::Msg(pid) = event {
                app.on_menu_exit(pid);
            }
        })
        .expect("canale del menu");
    // Il calendario è finito (X, Esc, o chiuso dal secondo clic): dimentica il pid.
    handle
        .insert_source(calendar_rx, |event, _, app| {
            if let ChannelEvent::Msg(pid) = event {
                app.on_calendar_exit(pid);
            }
        })
        .expect("canale del calendario");
    // Risultati dei comandi del pannello rapido (eseguiti in thread).
    handle
        .insert_source(quick_rx, |event, _, app| {
            if let ChannelEvent::Msg(m) = event {
                app.on_quick_msg(m);
            }
        })
        .expect("canale del pannello rapido");
    // Tray: rileggi tray-items.txt ogni secondo.
    handle.insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, app| { app.reload_tray(); TimeoutAction::ToDuration(Duration::from_secs(1)) }).expect("timer della tray");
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
    // Le superfici wgpu vanno distrutte prima di quelle Wayland.
    app.menu = None;
    app.quick = None;
    app.shield = None;
    drop(app.bar);
    drop(app.layer);
}

struct App {
    registry_state: RegistryState,
    output_state: OutputState,
    seat_state: SeatState,
    compositor: CompositorState,
    xdg_shell: XdgShell,
    shm: Shm,
    layer_shell: LayerShell,
    qh: QueueHandle<App>,
    cfg: PanelConfig,
    tr: Translator,
    layer: LayerSurface,
    gpu: Gpu,
    bar: Canvas,
    icons: IconLoader,
    /// Dimensioni in pixel logici.
    width: u32,
    height: u32,
    /// Scala intera comunicata dal compositor.
    scale: i32,
    configured: bool,
    exit: bool,
    windows: Vec<Window>,
    popup_for: Option<String>,
    hybrid: HybridState,
    _toplevel_manager: Option<ZwlrForeignToplevelManagerV1>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    /// Posizione del mouse sulla barra, in pixel logici.
    pointer_pos: Option<Pos2>,
    hover: Option<Target>,
    menu: Option<Menu>,
    quick: Option<Quick>,
    quick_tx: channel::Sender<QuickMsg>,
    /// Finestre ridotte a icona da "Mostra desktop", da ripristinare al clic successivo.
    desktop_hidden: Option<Vec<ZwlrForeignToplevelHandleV1>>,
    /// Il menu applicazioni (programma esterno): il suo pid finché è in esecuzione.
    menu_pid: Option<u32>,
    menu_tx: channel::Sender<u32>,
    /// Il calendario (programma esterno, `--stay`): il suo pid finché è aperto.
    calendar_pid: Option<u32>,
    calendar_tx: channel::Sender<u32>,
    /// Superficie trasparente che assorbe i clic mentre il menu è aperto.
    shield: Option<Shield>,
    /// Comando del menu da lanciare appena lo scudo è pronto (così il menu sta sopra).
    pending_menu: Option<String>,
    tray: Vec<TrayView>,
    tray_mtime: Option<std::time::SystemTime>,
}

impl App {
    /// Indici (in `self.windows`) delle finestre da mostrare.
    fn sync_hybrid(&mut self) {
        for a in self.hybrid.map.values_mut() { a.windows = 0; }
        for w in &self.windows {
            let exe = w.app_id.clone().to_lowercase();
            let entry = self.hybrid.map.entry(exe.clone()).or_insert_with(|| {
                let icon_name = w.app_id.clone();
                let icon_file = std::path::PathBuf::from(&icon_name);
                let mode = match self.hybrid.global_mode { lumeju_common::config::PanelMode::Task => hybrid::AppMode::Task, _ => hybrid::AppMode::Icon };
                hybrid::AppCache { exe: exe.clone(), icon_name, icon_file, mode, windows: 0 , titles: Vec::new(),}
            });
            entry.windows += 1;
        }
    }
    fn visible(&self) -> Vec<usize> {
        self.windows.iter().enumerate().filter(|(_, w)| w.ready).map(|(i, _)| i).collect()
    }

    /// Quante voci disegnare: se Hybrid/Icons, 1 per app_id, non 1 per finestra.

    /// Titoli delle finestre di un app_id (per lista 2-3 finestre).
    fn titles_for_app(&self, app_id: &str) -> Vec<String> {
        self.windows.iter().filter(|w| w.app_id.eq_ignore_ascii_case(app_id)).map(|w| w.title.clone()).collect()
    }
    /// Azione tasto destro per app_id: (etichetta, azione)
    fn context_action_for(&self, app_id: &str) -> (&'static str, &'static str) {
        let exe = app_id.to_string();
        self.hybrid.context_action(&exe)
    }

    fn panel_entries(&self) -> Vec<(String, Vec<usize>, bool)> {
        let mut out = Vec::new();
        let mut order: Vec<String> = Vec::new();
        let mut by_app: Vec<(String, Vec<usize>)> = Vec::new();
        for &idx in &self.visible() {
            let app = self.windows[idx].app_id.clone();
            if let Some(pos) = order.iter().position(|x| x.eq_ignore_ascii_case(&app)) { by_app[pos].1.push(idx); } else { order.push(app.clone()); by_app.push((app, vec![idx])); }
        }
        for (app, idxs) in by_app {
            let separate = match self.cfg.panel.mode { lumeju_common::config::PanelMode::Task => true, lumeju_common::config::PanelMode::Icons => false, _ => self.hybrid.is_separate(&app), };
            if separate { for wi in idxs { out.push((app.clone(), vec![wi], false)); } } else { out.push((app.clone(), idxs, true)); }
        }
        out
    }
    fn grouped_count(&self) -> usize {
        self.panel_entries().len()
    }
    fn layout(&self) -> layout::Layout {
        layout::compute_tray(&self.cfg, self.width as f32, self.height as f32, self.grouped_count(), self.tray.len())
    }

    pub(crate) fn redraw(&mut self) {
        // DEBUG 42g (commentato, tenuto per futuro uso): // DEBUG: scrive in /tmp/lumeju-panel-debug.log
// DEBUG 42g (commentato, tenuto per futuro uso):         {
// DEBUG 42g (commentato, tenuto per futuro uso):             use std::io::Write;
// DEBUG 42g (commentato, tenuto per futuro uso):             // DEBUG 42g (commentato, tenuto per futuro uso): if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/lumeju-panel-debug.log") {
// DEBUG 42g (commentato, tenuto per futuro uso):                 let _ = writeln!(f, "mode={:?} visible={} grouped={} app_ids={:?}", self.cfg.panel.mode, self.visible().len(), self.grouped_count(), self.windows.iter().map(|w| format!("{}|{}", w.app_id, w.title)).collect::<Vec<_>>());
// DEBUG 42g (commentato, tenuto per futuro uso):             }
// DEBUG 42g (commentato, tenuto per futuro uso):         }
        if !self.configured {
            return;
        }
        let views: Vec<WindowView> = {
            let mut v: Vec<WindowView> = Vec::new();
            for (app_id, idxs, is_group) in self.panel_entries() {
                if is_group {
                    let mut active=false; let mut minimized=false; let mut title=String::new();
                    for (k, &wi) in idxs.iter().enumerate() { let w=&self.windows[wi]; if k==0 { title=w.title.clone(); minimized=w.minimized; } if w.active { active=true; } }
                    v.push(WindowView { title, app_id: app_id.clone(), active, minimized, dots: idxs.len().min(3) });
                } else {
                    for &wi in &idxs { let w=&self.windows[wi]; v.push(WindowView { title: w.title.clone(), app_id: w.app_id.clone(), active: w.active, minimized: w.minimized, dots: 1 }); }
                }
            }
            v
        };
;
        let lay = self.layout();
        // Se l'elenco cambia, ricalcola cosa c'è sotto il mouse.
        self.hover = self.pointer_pos.and_then(|p| lay.hit(p));
        let now = chrono::Local::now();
        let clock = ClockText { time: now.format("%H:%M").to_string(), date: now.format("%d/%m/%y").to_string() };
        let (scale, hover) = (self.scale, self.hover);
        self.layer.wl_surface().set_buffer_scale(scale);
        let (cfg, icons) = (&self.cfg, &mut self.icons);
        self.bar.draw(&self.gpu, self.width, self.height, scale as f32, cfg.colors.bar_bg, |ui| {
            bar::draw(ui, cfg, &lay, &views, &self.tray, icons, hover, &clock, scale as f32)
        });
    }

    fn redraw_menu(&mut self) {
        if let Some(m) = &mut self.menu {
            m.draw(&self.gpu, &self.cfg, self.scale);
        }
    }

    fn set_pointer(&mut self, pos: Option<Pos2>) {
        self.pointer_pos = pos;
        let new = pos.and_then(|p| self.layout().hit(p));
        if new != self.hover {
            self.redraw();
        }
    }

    fn window_at(&self, i: usize) -> Option<&Window> {
        self.visible().get(i).map(|&idx| &self.windows[idx])
    }

    /// App_id distinti, in ordine di prima comparsa tra le finestre visibili.
    /// L'indice qui e' l'indice del gruppo: Target::Window(i) -> grouped_app_ids()[i].
    fn grouped_app_ids(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for &idx in &self.visible() {
            let k = self.windows[idx].app_id.clone();
            if !out.iter().any(|x| x.eq_ignore_ascii_case(&k)) { out.push(k); }
        }
        out
    }
    /// Indici (in self.windows) delle finestre visibili di un app_id.
    fn windows_for_app(&self, app_id: &str) -> Vec<usize> {
        self.visible().into_iter().filter(|&idx| self.windows[idx].app_id.eq_ignore_ascii_case(app_id)).collect()
    }

    /// Clic sinistro. Su un pulsante: come in Windows, porta in primo piano,
    /// oppure riduce a icona se è già quella in primo piano.
    fn left_click(&mut self, qh: &QueueHandle<Self>, serial: u32) {
        let Some(target) = self.pointer_pos.and_then(|p| self.layout().hit(p)) else {
            return;
        };
        match target {
            // Con il menu aperto si può cliccare solo su Start (per chiuderlo).
            _ if self.menu_pid.is_some() && target != Target::Start => {}
            Target::Window(i) => {
                // Gruppo: i e' l'indice del gruppo, non della finestra.
                let entries = self.panel_entries();
                let Some((app_id, idxs, is_group)) = entries.get(i).cloned() else { return };
                // Se il gruppo ha 2+ finestre e NON e' separato, apri la lista titoli.
                // Niente anteprime: solo titoli, uno sotto l'altro.
                let is_separate = !is_group;
                if idxs.len() >= 2 && !is_separate {
                    // Se la lista e' gia' aperta per questa app, chiudila (toggle).
                    if self.popup_for.as_deref() == Some(app_id.as_str()) {
                        self.popup_for = None;
                        self.menu = None;
                        return;
                    }
                    self.popup_for = Some(app_id.clone());
                    let mut items = Vec::new();
                    for &wi in &idxs {
                        let w = &self.windows[wi];
                        // Titolo: se e' generico (es. "Visualizzatore immagini" uguale per tutte),
                        // aggiungi un numero per distinguerle: "Titolo (2)".
                        let label = w.title.clone();
                        items.push(MenuItem { label, action: MenuAction::WindowActivate(w.handle.clone()) });
                    }
                    // open_menu vuole l'anchor del pulsante del gruppo.
                    let lay = self.layout();
                    let anchor = lay.apps.get(i).cloned().unwrap_or(lay.clock);
                    self.open_menu(qh, anchor, items, serial);
                    return;
                }
                self.popup_for = None;
                // 1 finestra, oppure gruppo separato: comportamento attuale.
                // Per il separato, i == indice finestra visibile solo se grouped==visible;
                // per sicurezza prendi la prima finestra del gruppo se i non mappa,
                // altrimenti la finestra visibile i-esima.
                let w_opt = if is_separate {
                    self.window_at(i)
                } else {
                    idxs.first().map(|&wi| &self.windows[wi])
                };
                let Some(w) = w_opt else { return };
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
            Target::Tray(i) => self.tray_activate(i),
            Target::ShowDesktop => self.toggle_show_desktop(),
            Target::Start => self.toggle_start_menu(),
            Target::Clock => self.toggle_calendar(),
        }
    }

    /// Il menu è un programma esterno (`[menu] command`, in lumeju-common.conf). Il pannello
    /// crea prima uno scudo trasparente a tutto schermo, poi lancia il menu sopra di esso.
    /// Un clic sullo scudo (cioè fuori dal menu) o su Start chiude il menu.
    fn toggle_start_menu(&mut self) {
        if self.menu_pid.is_some() || self.shield.is_some() {
            self.close_start_menu();
            return;
        }
        let cmd = self.cfg.menu.command.trim().to_string();
        if cmd.is_empty() {
            return;
        }
        // Aprire il menu chiude eventuali popup della barra (pannello rapido, menu contestuale).
        self.quick = None;
        self.menu = None;
        let surface = self.compositor.create_surface(&self.qh);
        let layer = self.layer_shell.create_layer_surface(&self.qh, surface, Shield::LAYER, Some("lumeju-shield"), None);
        self.shield = Some(Shield::new(layer));
        self.pending_menu = Some(cmd);
    }

    /// Lo scudo è pronto: ora si può lanciare il menu, che finirà sopra.
    fn spawn_menu(&mut self, cmd: String) {
        // `exec`: il processo è direttamente il menu e non la shell.
        let child = std::process::Command::new("sh").arg("-c").arg(format!("exec {cmd}")).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                eprintln!("lumeju-panel: impossibile avviare il menu '{cmd}': {e}");
                self.shield = None;
                return;
            }
        };
        let pid = child.id();
        self.menu_pid = Some(pid);
        let tx = self.menu_tx.clone();
        std::thread::spawn(move || {
            let _ = child.wait();
            let _ = tx.send(pid);
        });
    }

    fn close_start_menu(&mut self) {
        if let Some(pid) = self.menu_pid.take() {
            let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
        }
        self.pending_menu = None;
        self.shield = None;
    }

    /// Il menu è terminato: via lo scudo.
    fn on_menu_exit(&mut self, pid: u32) {
        if self.menu_pid == Some(pid) {
            self.menu_pid = None;
            self.shield = None;
        }
    }

    /// Calendario: clic sull'orologio = apri / chiudi (toggle).
    /// A differenza del menu non c'è scudo: il calendario `--stay` resta aperto e
    /// le altre finestre restano usabili, così l'orario resta sott'occhio.
    /// Si chiude con: secondo clic sull'orologio, X, Esc, o chiusura del programma.
    fn toggle_calendar(&mut self) {
        if self.calendar_pid.is_some() {
            self.close_calendar();
            return;
        }
        // Se [calendar] c'è ma senza `command` (config vecchie), serde mette "" :
        // si usa il predefinito invece di non fare niente.
        let cmd = self.cfg.calendar.command.trim().to_string();
        let cmd = if cmd.is_empty() { "lumeju-calendar --stay".to_string() } else { cmd };
        // Chiude eventuali popup della barra (pannello rapido, menu contestuale).
        self.quick = None;
        self.menu = None;
        let child = std::process::Command::new("sh").arg("-c").arg(format!("exec {cmd}")).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                eprintln!("lumeju-panel: impossibile avviare il calendario '{cmd}': {e}");
                return;
            }
        };
        let pid = child.id();
        self.calendar_pid = Some(pid);
        let tx = self.calendar_tx.clone();
        std::thread::spawn(move || {
            let _ = child.wait();
            let _ = tx.send(pid);
        });
    }

    fn close_calendar(&mut self) {
        if let Some(pid) = self.calendar_pid.take() {
            let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
        }
    }

    /// Il calendario è terminato: dimentica il pid, così il prossimo clic lo riapre.
    fn on_calendar_exit(&mut self, pid: u32) {
        if self.calendar_pid == Some(pid) {
            self.calendar_pid = None;
        }
    }


    fn reload_tray(&mut self) {
        let path = config::state_dir().join("tray-items.txt");
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if mtime == self.tray_mtime { return; }
        self.tray_mtime = mtime;
        let mut out = Vec::new();
        if let Ok(text) = std::fs::read_to_string(&path) {
            for line in text.lines() {
                let f: Vec<&str> = line.split(" | ").collect();
                if f.len() >= 3 { out.push(TrayView { id: f[0].to_string(), icon: f[1].to_string(), tooltip: f[2].to_string() }); }
            }
        }
        let changed = out.iter().map(|v| v.id.clone()).collect::<Vec<_>>() != self.tray.iter().map(|v| v.id.clone()).collect::<Vec<_>>();
        self.tray = out;
        if changed { self.redraw(); }
    }
    fn tray_activate(&self, i: usize) {
        let Some(tv) = self.tray.get(i) else { return; };
        let id = tv.id.clone();
        let _ = std::process::Command::new("lumeju-tray").arg("--activate").arg(id).spawn();
    }
    fn launch_exec_exists(app_id: &str) -> bool {
        let mut dirs = Vec::new();
        if let Some(h) = std::env::var_os("HOME") { dirs.push(std::path::PathBuf::from(h).join(".local/share/applications")); }
        dirs.push(std::path::PathBuf::from("/usr/local/share/applications"));
        dirs.push(std::path::PathBuf::from("/usr/share/applications"));
        for dir in &dirs {
            for cand in [format!("{app_id}.desktop"), format!("{}.desktop", app_id.to_lowercase())] {
                if let Ok(text) = std::fs::read_to_string(dir.join(cand)) { if text.lines().any(|l| l.starts_with("Exec=")) { return true; } }
            }
        }
        false
    }
    fn launch_new_window(app_id: &str) -> Option<String> {
        let mut dirs = Vec::new();
        if let Some(h) = std::env::var_os("HOME") { dirs.push(std::path::PathBuf::from(h).join(".local/share/applications")); }
        if let Ok(d) = std::env::var("XDG_DATA_DIRS") { for s in d.split(':') { if !s.is_empty() { dirs.push(std::path::PathBuf::from(s).join("applications")); } } }
        else { dirs.push(std::path::PathBuf::from("/usr/local/share/applications")); dirs.push(std::path::PathBuf::from("/usr/share/applications")); }
        for dir in &dirs {
            for cand in [format!("{app_id}.desktop"), format!("{}.desktop", app_id.to_lowercase())] {
                if let Ok(text) = std::fs::read_to_string(dir.join(cand)) {
                    for line in text.lines() {
                        if let Some(exec) = line.strip_prefix("Exec=") {
                            let mut cmd = String::new(); let mut chars = exec.chars().peekable();
                            while let Some(c) = chars.next() { if c == '%' { let _ = chars.next(); continue; } cmd.push(c); }
                            let cmd = cmd.trim().to_string();
                            if !cmd.is_empty() { let _ = std::process::Command::new("sh").arg("-c").arg(format!("exec {cmd}")).spawn(); return Some(cmd); }
                        }
                    }
                }
            }
        }
        None
    }

    /// Rilegge la configurazione (su SIGUSR1) e la applica subito.
    fn reload(&mut self) {
        let new = config::load_panel();
        if new.panel.height != self.cfg.panel.height {
            self.layer.set_size(0, new.panel.height);
            self.layer.set_exclusive_zone(new.panel.height as i32);
            self.layer.commit();
            self.height = new.panel.height;
        }
        self.icons = IconLoader::new(&new.icons);
        self.tr = Translator::load(&new.language);
        self.cfg = new;
        self.redraw();
    }

    /// Riduce a icona tutte le finestre visibili; al clic successivo le ripristina.
    fn toggle_show_desktop(&mut self) {
        if let Some(hidden) = self.desktop_hidden.take() {
            for h in hidden {
                if self.windows.iter().any(|w| w.handle == h) {
                    h.unset_minimized();
                }
            }
            return;
        }
        let to_hide: Vec<_> =
            self.windows.iter().filter(|w| w.ready && !w.minimized).map(|w| w.handle.clone()).collect();
        if to_hide.is_empty() {
            return;
        }
        for h in &to_hide {
            h.set_minimized();
        }
        self.desktop_hidden = Some(to_hide);
    }

    /// Clic destro: menu della finestra sotto il mouse.
    fn right_click(&mut self, qh: &QueueHandle<Self>, serial: u32) {
        let lay = self.layout();
        let target = self.pointer_pos.and_then(|p| lay.hit(p));
        if self.menu_pid.is_some() {
            return;
        }
        if target == Some(Target::ShowDesktop) {
            self.open_quick(qh, &lay, serial);
            return;
        }
        let Some(Target::Window(i)) = target else {
            return;
        };
        let entries_rc = self.panel_entries();
                let Some((_, idxs_rc, _)) = entries_rc.get(i).cloned() else { return };
                let Some(&wi_rc) = idxs_rc.first() else { return };
                let Some(w) = self.windows.get(wi_rc) else { return };
        let handle = w.handle.clone();
        let mut items = Vec::new();
        if w.minimized {
            items.push(MenuItem { label: self.tr.tr("panel-window-restore"), action: MenuAction::WindowRestore(handle.clone()) });
        } else {
            items.push(MenuItem { label: self.tr.tr("panel-window-minimize"), action: MenuAction::WindowMinimize(handle.clone()) });
        }
        items.push(MenuItem { label: self.tr.tr("panel-window-close"), action: MenuAction::WindowClose(handle) });
        let app_id = w.app_id.clone();
        if Self::launch_exec_exists(&app_id) { items.push(MenuItem { label: self.tr.tr("panel-window-new-window"), action: MenuAction::WindowNewWindow(app_id.clone()) }); }
        // Hybrid: Separa / Raggruppa per-app. La scelta resta fino al riavvio del desktop.
        let (label, is_sep) = if self.hybrid.is_separate(&app_id) { ("Raggruppa in icona", true) } else { ("Separa in compiti", false) };
        if matches!(self.cfg.panel.mode, lumeju_common::config::PanelMode::Hybrid) {
            let act = if is_sep { MenuAction::HybridGroup(app_id.clone()) } else { MenuAction::HybridSeparate(app_id.clone()) };
            items.push(MenuItem { label: label.to_string(), action: act });
        }
        self.open_menu(qh, lay.apps[i], items, serial);
    }

    /// Apre un menu sopra `anchor` (rettangolo in coordinate logiche della barra).
    fn open_menu(&mut self, qh: &QueueHandle<Self>, anchor: egui::Rect, items: Vec<MenuItem>, serial: u32) {
        self.menu = None;
        self.quick = None;
        let Some(seat) = self.seat.clone() else { return };
        let (w, h) = menu::size_for(items.len());

        let Ok(positioner) = XdgPositioner::new(&self.xdg_shell) else { return };
        positioner.set_size(w as i32, h as i32);
        positioner.set_anchor_rect(anchor.min.x as i32, anchor.min.y as i32, anchor.width() as i32, anchor.height() as i32);
        // Il menu si apre sopra il pulsante, centrato; se esce dallo schermo scorre di lato.
        positioner.set_anchor(xdg_positioner::Anchor::Top);
        positioner.set_gravity(xdg_positioner::Gravity::Top);
        positioner.set_constraint_adjustment(xdg_positioner::ConstraintAdjustment::SlideX);

        let surface = Surface::new(&self.compositor, qh).expect("superficie del menu");
        let Ok(popup) = Popup::from_surface(None, &positioner, qh, surface, &self.xdg_shell) else { return };
        self.layer.get_popup(popup.xdg_popup());
        // Il "grab" fa chiudere il menu al compositore quando si clicca altrove.
        popup.xdg_popup().grab(&seat, serial);
        popup.wl_surface().commit();

        let canvas = Canvas::new(&self.gpu, self.gpu.surface_for(popup.wl_surface()));
        self.menu = Some(Menu::new(canvas, popup, items));
    }

    fn redraw_quick(&mut self) {
        if let Some(q) = &mut self.quick {
            q.draw(&self.gpu, &self.cfg, &mut self.icons, &self.tr, self.scale);
        }
    }

    /// Pannello rapido: si apre sopra Mostra desktop, allineato a destra.
    fn open_quick(&mut self, qh: &QueueHandle<Self>, lay: &layout::Layout, serial: u32) {
        self.menu = None;
        self.quick = None;
        let Some(seat) = self.seat.clone() else { return };
        let Some((items, placed, size)) = quick::prepare(&self.cfg, &self.tr) else {
            return;
        };
        let anchor = lay.show_desktop.unwrap_or(lay.clock);
        let Ok(positioner) = XdgPositioner::new(&self.xdg_shell) else { return };
        positioner.set_size(size.0 as i32, size.1 as i32);
        positioner.set_anchor_rect(anchor.min.x as i32, anchor.min.y as i32, anchor.width() as i32, anchor.height() as i32);
        positioner.set_anchor(xdg_positioner::Anchor::TopRight);
        positioner.set_gravity(xdg_positioner::Gravity::TopLeft);
        positioner.set_constraint_adjustment(xdg_positioner::ConstraintAdjustment::SlideX);
        let surface = Surface::new(&self.compositor, qh).expect("superficie del pannello rapido");
        let Ok(popup) = Popup::from_surface(None, &positioner, qh, surface, &self.xdg_shell) else { return };
        self.layer.get_popup(popup.xdg_popup());
        popup.xdg_popup().grab(&seat, serial);
        popup.wl_surface().commit();

        let canvas = Canvas::new(&self.gpu, self.gpu.surface_for(popup.wl_surface()));
        let q = Quick::new(canvas, popup, &self.cfg, items, placed, size);
        for it in q.items.iter().filter(|i| i.available) {
            quick::refresh(&self.quick_tx, &it.def);
        }
        self.quick = Some(q);
    }

    /// Un comando ha finito: aggiorna la voce corrispondente.
    fn on_quick_msg(&mut self, m: QuickMsg) {
        let Some(q) = &mut self.quick else { return };
        let Some(idx) = q.items.iter().position(|i| i.def.id == m.id) else { return };
        let dragging = q.drag == Some(idx);
        let it = &mut q.items[idx];
        if let Some(on) = m.on {
            it.on = on;
        }
        if let (Some(v), false) = (m.value, dragging) {
            it.value = v;
        }
        it.detail = m.detail;
        self.redraw_quick();
    }

    /// Manda il valore di un cursore al comando `set`.
    fn quick_send_value(&self, idx: usize, value: u32) {
        let Some(q) = &self.quick else { return };
        let def = &q.items[idx].def;
        if let Some(cmd) = def.set.as_ref().map(|s| s.replace("{}", &value.to_string())) {
            quick::run_then_refresh(&self.quick_tx, def, cmd);
        }
    }

    fn quick_pointer(&mut self, kind: &PointerEventKind, pos: Pos2) {
        use lumeju_common::quick::ItemKind;
        match kind {
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                let Some(q) = &mut self.quick else { return };
                if let Some(idx) = q.drag {
                    let v = q.slider_value(idx, pos.x);
                    q.items[idx].value = v;
                    let due = q.last_set.elapsed() > Duration::from_millis(80);
                    if due {
                        q.last_set = std::time::Instant::now();
                        self.quick_send_value(idx, v);
                    }
                    self.redraw_quick();
                } else {
                    let h = q.hit(pos);
                    if h != q.hover {
                        q.hover = h;
                        self.redraw_quick();
                    }
                }
            }
            PointerEventKind::Leave { .. } => {
                if let Some(q) = &mut self.quick {
                    if q.drag.is_none() && q.hover.is_some() {
                        q.hover = None;
                        self.redraw_quick();
                    }
                }
            }
            PointerEventKind::Press { button, serial, .. } if *button == BTN_LEFT => {
                let Some(q) = &mut self.quick else { return };
                let Some(idx) = q.hit(pos) else { return };
                if !q.items[idx].available {
                    return;
                }
                match q.items[idx].def.kind {
                    ItemKind::Toggle => {
                        let it = &mut q.items[idx];
                        let cmd = if it.on { it.def.off.clone() } else { it.def.on.clone() };
                        it.on = !it.on; // subito, poi il comando conferma
                        if let Some(cmd) = cmd {
                            quick::run_then_refresh(&self.quick_tx, &it.def, cmd);
                        }
                        self.redraw_quick();
                    }
                    ItemKind::Link => {
                        if let Some(cmd) = q.items[idx].def.run.clone() {
                            quick::spawn_detached(&cmd);
                        }
                        self.quick = None;
                    }
                    ItemKind::Slider => {
                        let v = q.slider_value(idx, pos.x);
                        q.drag = Some(idx);
                        q.items[idx].value = v;
                        q.last_set = std::time::Instant::now();
                        self.quick_send_value(idx, v);
                        self.redraw_quick();
                    }
                }
            }
            PointerEventKind::Release { button, .. } if *button == BTN_LEFT => {
                let Some(q) = &mut self.quick else { return };
                if let Some(idx) = q.drag.take() {
                    let v = q.items[idx].value;
                    self.quick_send_value(idx, v);
                }
            }
            _ => {}
        }
    }

    fn run_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::WindowRestore(h) => {
                h.unset_minimized();
                if let Some(seat) = &self.seat {
                    h.activate(seat);
                }
            }
            MenuAction::WindowMinimize(h) => h.set_minimized(),
            MenuAction::WindowClose(h) => h.close(),
            MenuAction::WindowNewWindow(app_id) => { let _ = Self::launch_new_window(&app_id); }
            MenuAction::WindowActivate(h) => {
                h.unset_minimized();
                if let Some(seat) = &self.seat { h.activate(seat); }
                self.popup_for = None;
            }
            MenuAction::HybridSeparate(app_id) => {
                self.hybrid.separate(&app_id);
                self.popup_for = None;
                self.redraw();
            }
            MenuAction::HybridGroup(app_id) => {
                self.hybrid.group(&app_id);
                self.popup_for = None;
                self.redraw();
            }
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
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.shield.as_ref().is_some_and(|s| s.layer.wl_surface() == layer.wl_surface()) {
            self.shield = None;
            return;
        }
        self.exit = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        // Configurazione dello scudo: gli attacchiamo il buffer trasparente.
        let is_shield = self.shield.as_ref().is_some_and(|s| s.layer.wl_surface() == layer.wl_surface());
        if is_shield {
            if let Some(sh) = &mut self.shield {
                sh.attach(&self.shm, configure.new_size.0, configure.new_size.1);
            }
            if let Some(cmd) = self.pending_menu.take() {
                self.spawn_menu(cmd);
            }
            return;
        }
        self.width = NonZeroU32::new(configure.new_size.0).map_or(self.width, NonZeroU32::get);
        self.height = NonZeroU32::new(configure.new_size.1).map_or(self.height, NonZeroU32::get);
        self.configured = true;
        self.redraw();
    }
}

/// Richiesto da `XdgShell::bind`, ma la barra non crea finestre xdg: restano a vuoto.
impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &XdgWindow) {}
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &XdgWindow, _: WindowConfigure, _: u32) {}
}

impl PopupHandler for App {
    fn configure(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, popup: &Popup, _config: PopupConfigure) {
        if let Some(m) = &mut self.menu {
            if m.popup.wl_surface() == popup.wl_surface() {
                m.configured = true;
            }
        }
        if let Some(q) = &mut self.quick {
            if q.popup.wl_surface() == popup.wl_surface() {
                q.configured = true;
            }
        }
        self.redraw_menu();
        self.redraw_quick();
    }

    fn done(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, popup: &Popup) {
        // Il compositore ha chiuso il menu (clic fuori): lo distruggiamo.
        if self.menu.as_ref().is_some_and(|m| m.popup.wl_surface() == popup.wl_surface()) {
            self.menu = None;
        }
        if self.quick.as_ref().is_some_and(|q| q.popup.wl_surface() == popup.wl_surface()) {
            self.quick = None;
        }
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

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, seat: wl_seat::WlSeat) {
        if self.seat.is_none() {
            self.seat = Some(seat);
        }
    }

    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        // Il seat serve ad `activate` e al grab dei menu; lo memorizziamo qui perché
        // `new_seat` può arrivare in un momento in cui non ci interessa ancora.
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
    fn pointer_frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for event in events {
            let pos = Pos2::new(event.position.0 as f32, event.position.1 as f32);

            // Eventi sul pannello rapido
            if self.quick.as_ref().is_some_and(|q| q.popup.wl_surface() == &event.surface) {
                self.quick_pointer(&event.kind, pos);
                continue;
            }

            // Eventi sul menu a comparsa
            if self.menu.as_ref().is_some_and(|m| m.popup.wl_surface() == &event.surface) {
                match event.kind {
                    PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                        if let Some(m) = &mut self.menu {
                            let new = m.hit(pos);
                            if new != m.hover {
                                m.hover = new;
                                self.redraw_menu();
                            }
                        }
                    }
                    PointerEventKind::Leave { .. } => {
                        if let Some(m) = &mut self.menu {
                            if m.hover.is_some() {
                                m.hover = None;
                                self.redraw_menu();
                            }
                        }
                    }
                    PointerEventKind::Press { button, serial, .. } if button == BTN_LEFT => {
                        let action = self
                            .menu
                            .as_ref()
                            .and_then(|m| m.hover.map(|i| m.items[i].action.clone()));
                        if let Some(action) = action {
                            self.menu = None;
                            self.run_action(action);
                        }
                    }
                    _ => {}
                }
                continue;
            }

            // Clic sullo scudo (fuori dal menu applicazioni, con qualunque tasto): chiude il menu
            if self.shield.as_ref().is_some_and(|s| s.layer.wl_surface() == &event.surface) {
                if matches!(event.kind, PointerEventKind::Press { .. }) {
                    self.close_start_menu();
                }
                continue;
            }

            // Eventi sulla barra
            if self.layer.wl_surface() != &event.surface {
                continue;
            }
            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => self.set_pointer(Some(pos)),
                PointerEventKind::Leave { .. } => self.set_pointer(None),
                PointerEventKind::Press { button, serial, .. } if button == BTN_LEFT => {
                    self.pointer_pos = Some(pos);
                    self.left_click(qh, serial);
                }
                PointerEventKind::Press { button, serial, .. } if button == BTN_RIGHT => {
                    self.pointer_pos = Some(pos);
                    self.right_click(qh, serial);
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
