//! lumeju-confirm <logout|reboot|shutdown>
//!
//! Finestra al centro dello schermo (wlr-layer-shell, livello overlay) con un conto alla
//! rovescia. Invio o OK: esegue subito. Esc o Annulla: esce con codice 1 senza fare nulla.
//! Allo scadere del conto: esegue l'azione. Niente GTK, niente trasparenze, niente animazioni.

use std::num::NonZeroU32;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, vec2};
use lumeju_common::{
    config::{self, ConfirmConfig},
    i18n::Translator,
    palette::Rgb,
};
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
            Connection, Dispatch, QueueHandle, WEnum,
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

const W: u32 = 380;
const H: u32 = 150;
/// Codici evdev dei tasti (wl_keyboard li invia senza il +8 di xkb).
const KEY_ESC: u32 = 1;
const KEY_ENTER: u32 = 28;
const KEY_KPENTER: u32 = 96;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Logout,
    Reboot,
    Shutdown,
}

impl Action {
    fn parse(s: &str) -> Option<Action> {
        match s {
            "logout" => Some(Action::Logout),
            "reboot" => Some(Action::Reboot),
            "shutdown" => Some(Action::Shutdown),
            _ => None,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Action::Logout => "logout",
            Action::Reboot => "reboot",
            Action::Shutdown => "shutdown",
        }
    }
    fn command(self, cfg: &ConfirmConfig) -> String {
        match self {
            Action::Logout => cfg.session.logout_command.clone(),
            Action::Reboot => cfg.session.reboot_command.clone(),
            Action::Shutdown => cfg.session.shutdown_command.clone(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Ok,
    Cancel,
}

fn button_rect(b: Button) -> Rect {
    let (w, h, m) = (150.0, 34.0, 16.0);
    let y = H as f32 - m - h;
    match b {
        Button::Ok => Rect::from_min_size(Pos2::new(m, y), vec2(w, h)),
        Button::Cancel => Rect::from_min_size(Pos2::new(W as f32 - m - w, y), vec2(w, h)),
    }
}

fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

/// Esegue il comando dell'azione e restituisce il suo codice di uscita.
fn run(cmd: &str) -> ExitCode {
    match std::process::Command::new("sh").arg("-c").arg(cmd).status() {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::from(2),
        Err(e) => {
            eprintln!("lumeju-confirm: impossibile eseguire '{cmd}': {e}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    let Some(action) = std::env::args().nth(1).and_then(|a| Action::parse(&a)) else {
        eprintln!("uso: lumeju-confirm <logout|reboot|shutdown>");
        return ExitCode::from(64);
    };
    let cfg = config::load_confirm();
    let command = action.command(&cfg);
    if cfg.session.confirm_seconds == 0 {
        return run(&command);
    }
    let tr = Translator::load(&cfg.language);

    let conn = Connection::connect_to_env().expect("impossibile collegarsi a Wayland");
    let (globals, event_queue) = registry_queue_init(&conn).expect("registro Wayland");
    let qh = event_queue.handle();
    let compositor = CompositorState::bind(&globals, &qh).expect("manca wl_compositor");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("il compositor non offre wlr-layer-shell");

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("lumeju-confirm"), None);
    layer.set_anchor(Anchor::empty()); // senza ancore: centrata
    layer.set_size(W, H);
    layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    layer.commit();

    let (gpu, first) = Gpu::new(&conn, layer.wl_surface());
    let canvas = Canvas::new(&gpu, first);

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        seat_state: SeatState::new(&globals, &qh),
        cfg,
        tr,
        action,
        layer,
        gpu,
        canvas,
        scale: 1,
        configured: false,
        deadline: Instant::now() + Duration::from_secs(0),
        pointer: None,
        keyboard: None,
        hover: None,
        decision: None,
    };
    app.deadline = Instant::now() + Duration::from_secs(app.cfg.session.confirm_seconds as u64);

    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("ciclo di eventi");
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue).insert(handle.clone()).expect("sorgente Wayland");
    // Un tick al secondo: aggiorna il numero e controlla la scadenza (tempo misurato con Instant).
    handle
        .insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, app| {
            if Instant::now() >= app.deadline {
                app.decision = Some(true);
            } else {
                app.redraw();
            }
            TimeoutAction::ToDuration(Duration::from_secs(1))
        })
        .expect("timer");

    while app.decision.is_none() {
        event_loop.dispatch(None, &mut app).expect("errore nel ciclo di eventi");
    }
    let confirmed = app.decision == Some(true);
    // La superficie wgpu va distrutta prima di quella Wayland.
    drop(app.canvas);
    drop(app.layer);
    if confirmed {
        run(&command)
    } else {
        ExitCode::from(1)
    }
}

struct App {
    registry_state: RegistryState,
    output_state: OutputState,
    seat_state: SeatState,
    cfg: ConfirmConfig,
    tr: Translator,
    action: Action,
    layer: LayerSurface,
    gpu: Gpu,
    canvas: Canvas,
    scale: i32,
    configured: bool,
    deadline: Instant,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    hover: Option<Button>,
    /// Some(true) = conferma, Some(false) = annulla.
    decision: Option<bool>,
}

impl App {
    fn remaining(&self) -> i64 {
        let left = self.deadline.saturating_duration_since(Instant::now());
        // arrotonda per eccesso: "10 s" appena aperta, "1 s" fino alla fine
        left.as_secs_f64().ceil() as i64
    }

    fn redraw(&mut self) {
        if !self.configured {
            return;
        }
        let name = self.action.name();
        let title = self.tr.tr(&format!("confirm-title-{name}"));
        let text = self.tr.tr_num(&format!("confirm-text-{name}"), "seconds", self.remaining());
        let hint = self.tr.tr("confirm-hint");
        let cancel = self.tr.tr("common-cancel");
        let (pal, hover, scale) = (self.cfg.colors.clone(), self.hover, self.scale);
        self.layer.wl_surface().set_buffer_scale(scale);
        self.canvas.draw(&self.gpu, W, H, scale as f32, pal.menu_bg, |ui| {
            let p = ui.painter().clone();
            p.text(Pos2::new(16.0, 16.0), Align2::LEFT_TOP, &title, FontId::proportional(16.0), col(pal.text));
            p.text(Pos2::new(16.0, 50.0), Align2::LEFT_TOP, &text, FontId::proportional(13.0), col(pal.text));
            p.text(Pos2::new(16.0, 76.0), Align2::LEFT_TOP, &hint, FontId::proportional(11.0), col(pal.text).gamma_multiply(0.6));
            for (b, label) in [(Button::Ok, &title), (Button::Cancel, &cancel)] {
                let r = button_rect(b);
                let bg = if hover == Some(b) { pal.button_hover } else { pal.button_open };
                p.rect_filled(r, 0.0, col(bg));
                p.text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.0), col(pal.text));
                if b == Button::Ok {
                    // il pulsante predefinito (Invio) ha un filo di accento
                    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(2.0, col(pal.accent)));
                }
            }
            p.rect_stroke(ui.max_rect(), 0.0, Stroke::new(1.0, col(pal.button_hover)), egui::StrokeKind::Inside);
        });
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
        self.decision = Some(false);
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, c: LayerSurfaceConfigure, _: u32) {
        let _ = NonZeroU32::new(c.new_size.0); // dimensione fissa: la scelta è nostra
        if !self.configured {
            // Il conto parte quando la finestra compare, non quando parte il programma
            // (avviare la scheda grafica può richiedere un paio di secondi).
            self.deadline = Instant::now() + Duration::from_secs(self.cfg.session.confirm_seconds as u64);
        }
        self.configured = true;
        self.redraw();
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        match cap {
            Capability::Pointer if self.pointer.is_none() => {
                self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
            }
            // La tastiera si legge a mano: bastano i codici dei tasti, senza xkbcommon.
            Capability::Keyboard if self.keyboard.is_none() => {
                self.keyboard = Some(seat.get_keyboard(qh, ()));
            }
            _ => {}
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, _: Capability) {}
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for App {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key { key, state: WEnum::Value(wl_keyboard::KeyState::Pressed), .. } = event {
            match key {
                KEY_ENTER | KEY_KPENTER => state.decision = Some(true),
                KEY_ESC => state.decision = Some(false),
                _ => {}
            }
        }
    }
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for e in events {
            if self.layer.wl_surface() != &e.surface {
                continue;
            }
            let pos = Pos2::new(e.position.0 as f32, e.position.1 as f32);
            let under = [Button::Ok, Button::Cancel].into_iter().find(|b| button_rect(*b).contains(pos));
            match e.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    if under != self.hover {
                        self.hover = under;
                        self.redraw();
                    }
                }
                PointerEventKind::Leave { .. } => {
                    if self.hover.is_some() {
                        self.hover = None;
                        self.redraw();
                    }
                }
                PointerEventKind::Press { button, .. } if button == BTN_LEFT => match under {
                    Some(Button::Ok) => self.decision = Some(true),
                    Some(Button::Cancel) => self.decision = Some(false),
                    None => {}
                },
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
