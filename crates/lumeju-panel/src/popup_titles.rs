//! Lista titoli per icona raggruppata (2-3 finestre).
//! Niente anteprime: solo titoli, uno sotto l'altro.
//! Uso da main.rs:
//!   let titles = popup_titles::titles_for(&app.windows, &app_id);
//!   // mostra con il menu esistente (redraw_menu) oppure con un popup semplice
//!   // clic su riga i -> attiva windows[i]
pub fn titles_for(windows: &[(String, String)], app_id: &str) -> Vec<String> {
    // windows: Vec<(app_id, title)>
    windows.iter().filter(|(a, _)| a.eq_ignore_ascii_case(app_id)).map(|(_, t)| t.clone()).collect()
}
pub fn should_show_list(n_windows_for_app: usize) -> bool { n_windows_for_app >= 2 }
