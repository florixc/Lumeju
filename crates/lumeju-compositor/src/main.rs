// lumeju-compositor - DRM: disegna ombra + bordino + titlebar su /dev/dri/card0
// Usa DrmDeviceFd di Smithay (File da solo non implementa Device) + dumb-buffer software.
mod config;
mod decorations;

use config::Config;
use std::fs::{File, OpenOptions};
use smithay::backend::drm::DrmDeviceFd;
use smithay::reexports::drm::control::Device as DrmDeviceTrait;
use smithay::reexports::drm::control::{ResourceHandles, connector, crtc};
use smithay::reexports::drm::control::dumbbuffer::DumbBuffer;
use smithay::reexports::drm::buffer::Buffer;

fn hex_to_rgb(hex: &str) -> (u8,u8,u8) {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(128);
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(128);
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(128);
    (r,g,b)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.iter().find(|a| a.ends_with(".toml"))
        .cloned().unwrap_or_else(|| "lumeju/lumeju-compositor.toml".to_string());
    let cfg = Config::load(&path);
    let d = &cfg.decorations;
    println!("lumeju DRM draw - border {}px {} titlebar {}px ombra {} gradini",
        d.border_width, d.border_color, d.titlebar_height, d.steps);

    let file: File = match OpenOptions::new().read(true).write(true).open("/dev/dri/card0") {
        Ok(f) => f,
        Err(e) => { eprintln!("ERRORE apro /dev/dri/card0: {e}"); return; }
    };
    // Wrapper Smithay che implementa drm::control::Device
    let owned: std::os::fd::OwnedFd = file.into();
    let device = DrmDeviceFd::new(owned.into());
    println!("Aperto /dev/dri/card0");

    let res: ResourceHandles = match device.resource_handles() {
        Ok(r) => r,
        Err(e) => { eprintln!("ERRORE risorse DRM: {e:?}"); return; }
    };
    let mut chosen: Option<(connector::Handle, crtc::Handle, smithay::reexports::drm::control::Mode)> = None;
    for conn_handle in res.connectors() {
        let info = match device.get_connector(*conn_handle, false) {
            Ok(i) => i, Err(_) => continue,
        };
        if info.state() != connector::State::Connected { continue; }
        if info.modes().is_empty() { continue; }
        let mode = info.modes()[0];
        let enc = match info.encoders().first().and_then(|e| device.get_encoder(*e).ok()) {
            Some(e) => e, None => continue,
        };
        let crtc_handle = match enc.crtc() { Some(c) => c, None => continue };
        chosen = Some((*conn_handle, crtc_handle, mode));
        println!("Connettore {:?} connesso, modo {}x{} @{}Hz", conn_handle, mode.size().0, mode.size().1, mode.vrefresh());
        break;
    }
    let (conn, crtc_h, mode) = match chosen {
        Some(v) => v,
        None => { eprintln!("ERRORE: nessun monitor connesso trovato"); return; }
    };
    let (w, h) = (mode.size().0 as usize, mode.size().1 as usize);

    let mut dumb: DumbBuffer = match device.create_dumb_buffer((w as u32, h as u32), smithay::reexports::drm::buffer::DrmFourcc::Xrgb8888, 32) {
        Ok(b) => b,
        Err(e) => { eprintln!("ERRORE creo dumb-buffer: {e:?}"); return; }
    };
    let pitch = dumb.pitch() as usize;
    let mut map = match device.map_dumb_buffer(&mut dumb) {
        Ok(m) => m,
        Err(e) => { eprintln!("ERRORE mappo dumb-buffer: {e:?}"); return; }
    };
    let buf: &mut [u8] = map.as_mut();

    for y in 0..h {
        for x in 0..w {
            let o = y * pitch + x * 4;
            buf[o] = 0; buf[o+1] = 0; buf[o+2] = 0; buf[o+3] = 0;
        }
    }
    let win_w = 800.min(w-40); let win_h = 500.min(h-40);
    let wx = (w - win_w)/2; let wy = (h - win_h)/2;
    let border = d.border_width as usize;
    let title_h = d.titlebar_height as usize;
    let steps = d.steps as usize;
    let (br,bg,bb) = hex_to_rgb(&d.border_color);
    let (tr,tg,tb) = hex_to_rgb("#2A2A2A");

    let cache = decorations::build_cache(d);
    for i in 0..steps {
        let alpha = cache.shadow_steps_alphas.get(i).cloned().unwrap_or(0.0);
        let v = (255.0 * alpha * d.shadow_opacity) as u8;
        let pad = steps - i;
        let x0 = wx.saturating_sub(pad); let y0 = wy.saturating_sub(pad);
        let x1 = (wx+win_w+pad).min(w); let y1 = (wy+win_h+pad).min(h);
        for x in x0..x1 {
            for y in [y0, y1-1] {
                if y < h { let o = y*pitch + x*4; buf[o]=v; buf[o+1]=v; buf[o+2]=v; }
            }
        }
        for y in y0..y1 {
            for x in [x0, x1-1] {
                if x < w { let o = y*pitch + x*4; buf[o]=v; buf[o+1]=v; buf[o+2]=v; }
            }
        }
    }
    for y in wy..(wy+win_h).min(h) {
        for x in wx..(wx+win_w).min(w) {
            let o = y*pitch + x*4;
            let is_border = x < wx+border || x >= wx+win_w-border || y < wy+border || y >= wy+win_h-border;
            let is_title = y >= wy+border && y < wy+border+title_h;
            if is_border { buf[o]=bb; buf[o+1]=bg; buf[o+2]=br; }
            else if is_title { buf[o]=tb; buf[o+1]=tg; buf[o+2]=tr; }
            else { buf[o]=200; buf[o+1]=200; buf[o+2]=200; }
        }
    }
    // --- Bottoni titlebar: 3 quadrati 22px a destra, come da TOML ---
    let btn = d.titlebar_button_size as usize; // 22
    let btn_y = wy + border + (title_h - btn)/2;
    for (i, kind) in ["min", "max", "close"].iter().enumerate() {
        let bx = wx + win_w - border - (3 - i) * (btn + 4);
        // sfondo bottone grigio scuro, bordo 1px
        for y in btn_y..(btn_y+btn).min(h) {
            for x in bx..(bx+btn).min(w) {
                let o = y*pitch + x*4;
                let edge = x==bx || x==bx+btn-1 || y==btn_y || y==btn_y+btn-1;
                if edge { buf[o]=180; buf[o+1]=180; buf[o+2]=180; }
                else { buf[o]=70; buf[o+1]=70; buf[o+2]=70; }
            }
        }
        // simbolo: min = riga, max = quadrato, close = X (coordinate isize, cosi' possono essere negative)
        let cx = bx as isize + (btn as isize)/2;
        let cy = btn_y as isize + (btn as isize)/2;
        let (cr, cg, cb) = if *kind=="close" { (90u8, 200u8, 255u8) } else { (220u8, 220u8, 220u8) };
        let put = |buf: &mut [u8], px: isize, py: isize| {
            if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                let o = (py as usize)*pitch + (px as usize)*4;
                buf[o]=cb; buf[o+1]=cg; buf[o+2]=cr;
            }
        };
        for k in -4isize..=4isize {
            match *kind {
                "min" => put(buf, cx+k, cy),
                "max" => {
                    put(buf, cx+k, cy-4); put(buf, cx+k, cy+4);
                    put(buf, cx-4, cy+k); put(buf, cx+4, cy+k);
                }
                _ => { put(buf, cx+k, cy+k); put(buf, cx+k, cy-k); }
            }
        }
    }

    
    // --- Titolo "Lumeju" + bottone menu a sinistra, disegnati per ultimi ---
    // Bottone menu: quadrato 22px a sinistra, con 3 righe (hamburger)
    let menu_x = wx + border + 4;
    let menu_y = wy + border + (title_h - btn)/2;
    for y in menu_y..(menu_y+btn).min(h) {
        for x in menu_x..(menu_x+btn).min(w) {
            let o = y*pitch + x*4;
            let edge = x==menu_x || x==menu_x+btn-1 || y==menu_y || y==menu_y+btn-1;
            if edge { buf[o]=180; buf[o+1]=180; buf[o+2]=180; } else { buf[o]=70; buf[o+1]=70; buf[o+2]=70; }
        }
    }
    for row in [0isize, 4, 8] {
        for k in -6isize..=6isize {
            let px = menu_x as isize + 11 + k; let py = menu_y as isize + 11 + row - 4;
            if px>=0 && py>=0 && (px as usize)<w && (py as usize)<h {
                let o=(py as usize)*pitch+(px as usize)*4; buf[o]=220; buf[o+1]=220; buf[o+2]=220;
            }
        }
    }
    // Titolo "Lumeju": lettere 5x7, pixel bianchi, a sinistra dopo il bottone menu
    let glyphs: [(&str, [u8;7]); 6] = [
        ("L", [0b10000,0b10000,0b10000,0b10000,0b10000,0b10000,0b11111]),
        ("u", [0b00000,0b00000,0b10101,0b10101,0b10101,0b10101,0b01110]),
        ("m", [0b00000,0b00000,0b11010,0b10101,0b10101,0b10101,0b10101]),
        ("e", [0b00000,0b00000,0b01110,0b10001,0b11111,0b10000,0b01110]),
        ("j", [0b00100,0b00000,0b00100,0b00100,0b00100,0b10100,0b01000]),
        ("u", [0b00000,0b00000,0b10101,0b10101,0b10101,0b10101,0b01110]),
    ];
    let mut tx = menu_x + btn + 10;
    let ty = wy + border + (title_h - 14)/2; // 7px x scala 2 = 14px
    for (_, rows) in glyphs.iter() {
        for (ry, rowbits) in rows.iter().enumerate() {
            for cx in 0..5 {
                if (rowbits >> (4-cx)) & 1 == 1 {
                    // ogni pixel -> quadrato 2x2, scala 2
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let px = tx + cx*2 + dx; let py = ty + ry*2 + dy;
                            if px < w && py < h { let o=py*pitch+px*4; buf[o]=230; buf[o+1]=230; buf[o+2]=230; }
                        }
                    }
                }
            }
        }
        tx += 14; // 7px (5 + 2 spazio) x scala 2
    }

        drop(map);

    let fb = match device.add_framebuffer(&dumb, 24, 32) {
        Ok(f) => f,
        Err(e) => { eprintln!("ERRORE creo framebuffer: {e:?}"); return; }
    };
    if let Err(e) = device.set_crtc(crtc_h, Some(fb), (0,0), &[conn], Some(mode)) {
        eprintln!("ERRORE set_crtc: {e:?}"); return;
    }
    println!("DISEGNATO su DRM: finestra {}x{} a ({},{}) - vedi lo schermo in TTY", win_w, win_h, wx, wy);
    println!("Resta 10 secondi, poi torno a Labwc con Ctrl+Alt+F1");
    std::thread::sleep(std::time::Duration::from_secs(10));
    println!("Fatto.");
}
