use serde::Deserialize;
use std::fs;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default)] pub compositor: Compositor,
    #[serde(default)] pub decorations: Decorations,
    #[serde(default)] pub window: Window,
    #[serde(default)] pub window_switcher: WindowSwitcher,
    #[serde(default)] pub xwayland: XWayland,
    #[serde(default)] pub cursor: Cursor,
    #[serde(default)] pub fonts: Fonts,
    #[serde(default)] pub screenshot: Screenshot,
    #[serde(default)] pub magnifier: Magnifier,
}

impl Config {
    pub fn load(path: &str) -> Self {
        let text = fs::read_to_string(path).unwrap_or_default();
        toml::from_str(&text).unwrap_or_default()
    }
}

impl Default for Config { fn default() -> Self { toml::from_str("").unwrap() } }

#[derive(Debug, Clone, Deserialize)]
pub struct Compositor {
    pub damage_tracking: bool,
    pub cache_decorations: bool,
    pub vsync: bool,
    pub max_fps: u32,
    pub redraw_only_changed: bool,
}
impl Default for Compositor {
    fn default() -> Self { Self { damage_tracking: true, cache_decorations: true, vsync: true, max_fps: 60, redraw_only_changed: true } }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Decorations {
    pub borders: bool,
    pub border_width: u32,
    pub border_color: String,
    pub border_color_active: String,
    pub border_opacity: f32,
    pub radius: u32,
    pub opacity: f32,
    pub blur: bool,
    pub shadow: bool,
    pub shadow_offset: i32,
    pub shadow_color: String,
    pub shadow_opacity: f32,
    pub shadow_blur: bool,
    pub animations: bool,
    pub titlebar_height: u32,
    pub titlebar_font_size: u32,
    pub titlebar_button_size: u32,
    pub window_icon: bool,
    pub window_menu_button: bool,
    pub window_menu_position: String,
    pub window_menu_base: Vec<String>,
    pub window_menu_app_items: bool,
    pub window_menu_app_position: String,
    pub respect_csd: bool,
    pub force_ssd_for: Vec<String>,
    pub steps: u32,
}
impl Default for Decorations {
    fn default() -> Self {
        Self {
            borders: true, border_width: 2, border_color: "#808080".into(), border_color_active: "#A0A0A0".into(),
            border_opacity: 0.8, radius: 8, opacity: 1.0, blur: false,
            shadow: true, shadow_offset: 0, shadow_color: "#000000".into(), shadow_opacity: 0.3, shadow_blur: false,
            animations: false, titlebar_height: 28, titlebar_font_size: 11, titlebar_button_size: 22,
            window_icon: true, window_menu_button: true, window_menu_position: "left".into(),
            window_menu_base: vec!["minimize".into(),"maximize".into(),"move".into(),"resize".into(),"always_on_top".into()],
            window_menu_app_items: true, window_menu_app_position: "after_base".into(),
            respect_csd: true, force_ssd_for: vec![], steps: 8,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Window {
    pub resize: bool, pub resize_border: u32, #[serde(rename = "move")] pub move_: bool,
    pub maximize_on_doubleclick: bool, pub minimize: bool,
    pub snap: bool, pub snap_edge: u32, pub snap_to_windows: bool, pub snap_to_screen: bool,
}
impl Default for Window {
    fn default() -> Self { Self { resize: true, resize_border: 8, move_: true, maximize_on_doubleclick: true, minimize: true, snap: true, snap_edge: 8, snap_to_windows: true, snap_to_screen: true } }
}
// serde rename for `move` keyword
#[derive(Debug, Clone, Deserialize)]
pub struct WindowSwitcher { pub shortcut: String, pub show_icons: bool }
impl Default for WindowSwitcher { fn default() -> Self { Self { shortcut: "Alt + Tab".into(), show_icons: true } } }
#[derive(Debug, Clone, Deserialize)]
pub struct XWayland { pub enabled: bool, pub lazy: bool }
impl Default for XWayland { fn default() -> Self { Self { enabled: true, lazy: true } } }
#[derive(Debug, Clone, Deserialize)]
pub struct Cursor { pub theme: String, pub size: u32 }
impl Default for Cursor { fn default() -> Self { Self { theme: "Adwaita".into(), size: 24 } } }
#[derive(Debug, Clone, Deserialize)]
pub struct Fonts { pub family: String, pub size: u32, pub antialias: bool, pub hinting: bool, pub hint_style: String, pub subpixel: String, pub lcdfilter: String }
impl Default for Fonts { fn default() -> Self { Self { family: "Sans".into(), size: 11, antialias: true, hinting: true, hint_style: "slight".into(), subpixel: "rgb".into(), lcdfilter: "default".into() } } }
#[derive(Debug, Clone, Deserialize)]
pub struct Screenshot { pub directory: String, pub format: String, pub copy_to_clipboard: bool, pub delay_default: u32, pub delay_options: Vec<u32>, pub crop_after_capture: bool, pub magnifier: bool, pub magnifier_zoom: u32, pub magnifier_size: u32, pub magnifier_position: String, pub shortcut: String, pub shortcut_hint: String }
impl Default for Screenshot { fn default() -> Self { Self { directory: "~/Immagini/Screenshot".into(), format: "png".into(), copy_to_clipboard: true, delay_default: 0, delay_options: vec![0,3,5,10], crop_after_capture: true, magnifier: true, magnifier_zoom: 4, magnifier_size: 120, magnifier_position: "auto".into(), shortcut: "Stamp".into(), shortcut_hint: "Stamp = tasto per catturare lo schermo".into() } } }
#[derive(Debug, Clone, Deserialize)]
pub struct Magnifier { pub enabled: bool, pub mode: String, pub zoom: u32, pub zoom_steps: Vec<u32>, pub size: u32, pub follow_mouse: bool, pub smooth: bool, pub show_cursor: bool, pub show_ui: bool, pub show_shortcuts: bool, pub show_keycaps: bool, pub show_super_hint: bool, pub super_hint_text: String, pub toggle: String, pub zoom_in: String, pub zoom_out: String, pub reset: String, pub zoom_in_alt: String, pub zoom_out_alt: String, pub show_osd: bool, pub osd_timeout: u32 }
impl Default for Magnifier { fn default() -> Self { Self { enabled: false, mode: "lens".into(), zoom: 2, zoom_steps: vec![1,2,4,8], size: 300, follow_mouse: true, smooth: false, show_cursor: true, show_ui: true, show_shortcuts: true, show_keycaps: true, show_super_hint: true, super_hint_text: "⊞ = tasto con il logo del sistema".into(), toggle: "Super + Plus".into(), zoom_in: "Super + Plus".into(), zoom_out: "Super + Minus".into(), reset: "Super + 0".into(), zoom_in_alt: "Ctrl + Alt + Plus".into(), zoom_out_alt: "Ctrl + Alt + Minus".into(), show_osd: true, osd_timeout: 1 } } }
