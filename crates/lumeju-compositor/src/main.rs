mod config;
mod decorations;

fn main() {
    // Copia lumeju-compositor.toml in lumeju/lumeju-common.conf
    // oppure in ~/.config/lumeju/lumeju-compositor.toml
    // Il file è lo stesso: se lo copi in common, lo legge da lì.
    let path = std::env::args().nth(1).unwrap_or_else(|| "lumeju/lumeju-compositor.toml".to_string());
    let cfg = config::Config::load(&path);
    println!("lumeju-compositor 0.1.0");
    println!("config: {}", path);
    println!("decorations: border {}px {} opacity={} radius={} steps={} shadow offset={} opacity={}",
        cfg.decorations.border_width, cfg.decorations.border_color,
        cfg.decorations.border_opacity, cfg.decorations.radius,
        cfg.decorations.steps, cfg.decorations.shadow_offset, cfg.decorations.shadow_opacity);
    println!("titlebar: height={} icon={} menu={} csd_rispettato={}",
        cfg.decorations.titlebar_height, cfg.decorations.window_icon,
        cfg.decorations.window_menu_button, cfg.decorations.respect_csd);
    println!("screenshot: dir={} shortcut={} lente_crop={}x",
        cfg.screenshot.directory, cfg.screenshot.shortcut, cfg.screenshot.magnifier_zoom);
    println!("magnifier: {} {} toggle={} zoom_in={} zoom_out={} reset={}",
        if cfg.magnifier.enabled { "on" } else { "off" }, cfg.magnifier.mode,
        cfg.magnifier.toggle, cfg.magnifier.zoom_in, cfg.magnifier.zoom_out, cfg.magnifier.reset);
    println!("window: resize={} snap={} switcher={}",
        cfg.window.resize, cfg.window.snap, cfg.window_switcher.shortcut);
    println!("xwayland: enabled={} lazy={}", cfg.xwayland.enabled, cfg.xwayland.lazy);
    println!("cursor: {} {}", cfg.cursor.theme, cfg.cursor.size);
    println!("fonts: {} {} hint={} subpixel={}", cfg.fonts.family, cfg.fonts.size, cfg.fonts.hint_style, cfg.fonts.subpixel);

    // Cache: angoli + ombra calcolati una volta
    let cache = decorations::build_cache(&cfg.decorations);
    println!("cache: angoli {} spicchi, ombra {} gradini", cache.corners[0].alphas.len(), cache.shadow_steps_alphas.len());
    println!("draw order: {:?}", decorations::draw_order());
    println!("TODO: qui collegare Smithay/wlroots - per ora è lo scheletro che legge il TOML.");
    println!("TODO: damage_tracking={} vsync={} max_fps={}", cfg.compositor.damage_tracking, cfg.compositor.vsync, cfg.compositor.max_fps);
}
