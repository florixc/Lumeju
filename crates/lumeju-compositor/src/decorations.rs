use crate::config::Decorations;

// 9-patch: 4 angoli + 4 lati, calcolati una volta e tenuti in RAM.
#[derive(Debug, Clone)]
pub struct CornerTile {
    pub size: u32,
    // alfa per ogni spicchio da 1px, da quasi 0 a border_opacity
    pub alphas: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct DecorationCache {
    pub corners: [CornerTile; 4],
    pub shadow_steps_alphas: Vec<f32>,
    pub top_edge_1px: (String, f32),
    pub side_edge_1px: (String, f32),
}

pub fn build_cache(d: &Decorations) -> DecorationCache {
    // Angoli: steps spicchi, alfa che sale linearmente fino a border_opacity
    let mut alphas = Vec::new();
    for i in 1..=d.steps {
        alphas.push(d.border_opacity * i as f32 / d.steps as f32);
    }
    let corner = CornerTile { size: d.radius, alphas: alphas.clone() };
    // Ombra: steps rettangoli da 1px, alfa che sale fino a shadow_opacity
    // shadow_offset = 0 -> simmetrica, sole in fronte, come Labwc
    let mut shadow_alphas = Vec::new();
    for i in 1..=d.steps {
        shadow_alphas.push(d.shadow_opacity * i as f32 / d.steps as f32);
    }
    DecorationCache {
        corners: [corner.clone(), corner.clone(), corner.clone(), corner],
        shadow_steps_alphas: shadow_alphas,
        top_edge_1px: (d.border_color.clone(), d.border_opacity),
        side_edge_1px: (d.border_color.clone(), d.border_opacity),
    }
}

pub fn should_draw_decorations(d: &Decorations, app_has_csd: bool, app_name: &str) -> bool {
    // Se l'app ha già la sua barra (Chrome) e non è forzata, non aggiungere la nostra
    if app_has_csd && d.respect_csd && !d.force_ssd_for.iter().any(|a| a == app_name) {
        return false;
    }
    d.borders
}

// Esempio di disegno: 1) ombra 2) bordo 3) finestra
// In un compositor vero qui chiami Smithay/wlroots, non disegni a mano.
// Questa funzione è la logica, non il rendering.
pub fn draw_order() -> [&'static str; 3] {
    ["shadow (steps rettangoli 1px, simmetrica se offset=0)", "border (4 angoli in cache + 4 lati 1px stirati)", "window opaca"]
}
