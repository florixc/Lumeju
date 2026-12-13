mod config;
mod decorations;

use config::Config;
use smithay::backend::renderer::{Color32F, Frame, Renderer};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::winit::{self, WinitEvent};
use smithay::utils::{Rectangle, Transform};

fn main() {
    let path = std::env::args().nth(1)
        .unwrap_or_else(|| "lumeju/lumeju-compositor.toml".to_string());
    let cfg = Config::load(&path);
    let titlebar_h = cfg.decorations.titlebar_height as i32;
    let border = cfg.decorations.border_width as i32;
    let steps = cfg.decorations.steps as i32; // 8
    let shadow_opacity = cfg.decorations.shadow_opacity; // 0.3

    println!("lumeju-compositor - ombra ad anelli {} gradini opacity={} offset=0", steps, shadow_opacity);

    let cache = decorations::build_cache(&cfg.decorations);
    println!("cache: {} spicchi, {} gradini", cache.corners[0].alphas.len(), cache.shadow_steps_alphas.len());

    let (mut backend, mut input) = winit::init::<GlesRenderer>().expect("winit backend");
    backend.window().set_title("Lumeju Compositor - Smithay");
    println!("Finestra aperta - chiudila con la X");

    let mut needs_redraw = true;
    loop {
        let mut should_quit = false;
        input.dispatch_new_events(|event| match event {
            WinitEvent::CloseRequested => should_quit = true,
            WinitEvent::Resized { .. } => needs_redraw = true,
            _ => {}
        });
        if should_quit { break; }
        if !needs_redraw {
            std::thread::sleep(std::time::Duration::from_millis(10));
            continue;
        }
        needs_redraw = false;

        let _ = backend.bind();
        let size = backend.window_size();
        let full = Rectangle::from_loc_and_size((0, 0), size);
        let x = 20;
        let y = 20;
        let w = size.w - 40;
        let h = size.h - 40;
        let inner = Rectangle::from_loc_and_size((x, y), (w, h));
        let titlebar_y = size.h - 20 - titlebar_h;
        let titlebar = Rectangle::from_loc_and_size((x, titlebar_y), (w, titlebar_h));
        let b_left = Rectangle::from_loc_and_size((x, y), (border, h));
        let b_right = Rectangle::from_loc_and_size((x + w - border, y), (border, h));
        let b_bottom = Rectangle::from_loc_and_size((x, y), (w, border));
        let b_top = Rectangle::from_loc_and_size((x, y + h - border), (w, border));

        let mut frame = match backend.renderer().render(size, Transform::Normal) {
            Ok(f) => f,
            Err(e) => { eprintln!("render: {e:?}"); break; }
        };
        let _ = frame.clear(Color32F::new(0.85, 0.85, 0.88, 1.0), &[full]); // sfondo PROVA chiaro per vedere ombra

        // --- Ombra ad anelli: ogni gradino = 4 strisce da 1px, non un rettangolo pieno ---
        // Vicino alla finestra: alpha 0.3, lontano: quasi 0. Simmetrica, offset=0
        for d in 1..=steps {
            let alpha = shadow_opacity * (1.0 - ((d - 1) as f32 / steps as f32));
            let c = Color32F::new(0.0, 0.0, 0.0, alpha);
            // d=1 = anello attaccato alla finestra, d=8 = anello piu' esterno
            let sx = x - d;
            let sy = y - d;
            let sw = w + d * 2;
            let sh = h + d * 2;
            let left = Rectangle::from_loc_and_size((sx, sy), (1, sh));
            let right = Rectangle::from_loc_and_size((sx + sw - 1, sy), (1, sh));
            let bottom = Rectangle::from_loc_and_size((sx, sy), (sw, 1));
            let top = Rectangle::from_loc_and_size((sx, sy + sh - 1), (sw, 1));
            let _ = frame.clear(c, &[left, right, bottom, top]);
        }

        let _ = frame.clear(Color32F::new(0.20, 0.20, 0.24, 1.0), &[inner]);
        let _ = frame.clear(Color32F::new(0.50, 0.50, 0.50, 1.0), &[titlebar]);
        let border_color = Color32F::new(0.50, 0.50, 0.50, cfg.decorations.border_opacity);
        let _ = frame.clear(border_color, &[b_left, b_right, b_bottom, b_top]);
        let _ = frame.finish();
        let _ = backend.submit(Some(&[full]));
    }
    println!("Chiuso.");
}
