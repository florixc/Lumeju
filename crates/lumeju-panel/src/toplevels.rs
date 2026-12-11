//! Elenco delle finestre aperte, via wlr-foreign-toplevel-management
//! (supportato da labwc). Per ora è sola lettura: titolo, app_id e stato.

use smithay_client_toolkit::reexports::client::{
    event_created_child, Connection, Dispatch, QueueHandle,
};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};

use crate::App;

/// Valori dell'array `state` del protocollo.
const STATE_MINIMIZED: u32 = 1;
const STATE_ACTIVATED: u32 = 2;

pub struct Window {
    pub handle: ZwlrForeignToplevelHandleV1,
    pub title: String,
    pub app_id: String,
    pub active: bool,
    pub minimized: bool,
    /// Diventa vero al primo evento `done`: prima i dati sono incompleti.
    pub ready: bool,
}

impl App {
    fn window_mut(&mut self, handle: &ZwlrForeignToplevelHandleV1) -> Option<&mut Window> {
        self.windows.iter_mut().find(|w| &w.handle == handle)
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for App {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } => {
                state.windows.push(Window {
                    handle: toplevel,
                    title: String::new(),
                    app_id: String::new(),
                    active: false,
                    minimized: false,
                    ready: false,
                });
            }
            zwlr_foreign_toplevel_manager_v1::Event::Finished => {}
            _ => {}
        }
    }

    // L'evento `toplevel` crea un nuovo oggetto: va dichiarato.
    event_created_child!(App, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for App {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::Event;
        match event {
            Event::Title { title } => {
                if let Some(w) = state.window_mut(handle) {
                    w.title = title;
                }
            }
            Event::AppId { app_id } => {
                if let Some(w) = state.window_mut(handle) {
                    w.app_id = app_id;
                }
            }
            Event::State { state: raw } => {
                // Array di u32 in ordine nativo.
                let flags: Vec<u32> = raw
                    .chunks_exact(4)
                    .map(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                if let Some(w) = state.window_mut(handle) {
                    w.active = flags.contains(&STATE_ACTIVATED);
                    w.minimized = flags.contains(&STATE_MINIMIZED);
                }
            }
            Event::Done => {
                if let Some(w) = state.window_mut(handle) {
                    w.ready = true;
                }
                state.redraw();
            }
            Event::Closed => {
                state.windows.retain(|w| &w.handle != handle);
                handle.destroy();
                state.redraw();
            }
            _ => {}
        }
    }
}
