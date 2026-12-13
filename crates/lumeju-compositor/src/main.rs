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

    println!("lumeju-compositor 0.1.0 - Smithay");
    println!("border {}px {} titlebar={}px - redraw solo quando serve",
        cfg.decorations.border_width, cfg.decorations.border_color, titlebar_h);

    let cache = decorations::build_cache(&cfg.decorations);
    println!("cache: {} spicchi angolo, {} gradini ombra",
        cache.corners[0].alphas.len(), cache.shadow_steps_alphas.len());

    let (mut backend, mut input) = winit::init::<GlesRenderer>().expect("winit backend");
    backend.window().set_title("Lumeju Compositor - Smithay");
    println!("Finestra aperta - chiudila con la X");

    // Disegna una volta all'avvio, poi solo quando il sistema chiede un redraw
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
            // Non ridisegnare: dormi un po' e aspetta il prossimo evento.
            // Prima disegnavamo 60 volte/sec anche se fermo = scattoso + CPU alta
            std::thread::sleep(std::time::Duration::from_millis(10));
            continue;
        }
        needs_redraw = false;

        let _ = backend.bind();
        let size = backend.window_size();
        let full = Rectangle::from_loc_and_size((0, 0), size);
        let inner = Rectangle::from_loc_and_size((20, 20), (size.w - 40, size.h - 40));
        let titlebar_y = size.h - 20 - titlebar_h;
        let titlebar = Rectangle::from_loc_and_size((20, titlebar_y), (size.w - 40, titlebar_h));

        let mut frame = match backend.renderer().render(size, Transform::Normal) {
            Ok(f) => f,
            Err(e) => { eprintln!("render: {e:?}"); break; }
        };
        let _ = frame.clear(Color32F::new(0.10, 0.10, 0.14, 1.0), &[full]);
        let _ = frame.clear(Color32F::new(0.20, 0.20, 0.24, 1.0), &[inner]);
        let _ = frame.clear(Color32F::new(0.50, 0.50, 0.50, 1.0), &[titlebar]);
        let _ = frame.finish();
        let _ = backend.submit(Some(&[full]));
    }
    println!("Chiuso.");
}
