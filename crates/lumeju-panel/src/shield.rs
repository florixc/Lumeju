//! "Scudo": superficie trasparente a tutto schermo (barra compresa) che sta sotto il menu
//! applicazioni. Mentre il menu è aperto assorbe i clic: un clic fuori dal menu (con
//! qualunque tasto, anche sul pulsante Start) lo chiude. Non disegna niente: un buffer
//! tutto a zero.

use smithay_client_toolkit::{
    reexports::client::protocol::wl_shm,
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerSurface},
        WaylandSurface,
    },
    shm::{
        slot::{Buffer, SlotPool},
        Shm,
    },
};

pub struct Shield {
    pub layer: LayerSurface,
    pool: Option<SlotPool>,
    buffer: Option<Buffer>,
    size: (i32, i32),
}

impl Shield {
    pub fn new(layer: LayerSurface) -> Shield {
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, 0);
        // -1: copre l'intero schermo, anche la zona riservata alla barra.
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        Shield { layer, pool: None, buffer: None, size: (0, 0) }
    }

    /// Stesso livello del menu (fuzzel): lo scudo si crea prima e resta sotto.
    pub const LAYER: Layer = Layer::Overlay;

    /// Dopo la configurazione: attacca un buffer trasparente della dimensione richiesta.
    pub fn attach(&mut self, shm: &Shm, width: u32, height: u32) {
        let (w, h) = (width.max(1) as i32, height.max(1) as i32);
        if self.size == (w, h) && self.buffer.is_some() {
            return; // già attaccato: il compositore può rimandare la configurazione più volte
        }
        self.size = (w, h);
        let stride = w * 4;
        let mut pool = match SlotPool::new((stride * h) as usize, shm) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("lumeju-panel: scudo non creato: {e}");
                return;
            }
        };
        let Ok((buffer, canvas)) = pool.create_buffer(w, h, stride, wl_shm::Format::Argb8888) else {
            return;
        };
        canvas.fill(0);
        let surface = self.layer.wl_surface();
        surface.damage_buffer(0, 0, w, h);
        if buffer.attach_to(surface).is_ok() {
            self.layer.commit();
        }
        self.pool = Some(pool);
        self.buffer = Some(buffer);
    }
}
