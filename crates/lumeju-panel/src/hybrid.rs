//! Stato ibrido per-app: HashMap keyed by exe (nome eseguibile).
//! Memorizza icona + modalita' per-app. Si azzera al riavvio del desktop,
//! come richiesto: nessuna persistenza su disco.
use std::collections::HashMap;
use std::path::PathBuf;
use lumeju_common::config::PanelMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode { Icon, Task }

#[derive(Debug, Clone)]
pub struct AppCache {
    pub exe: String,
    pub icon_name: String,
    pub icon_file: PathBuf,
    pub mode: AppMode,
    pub windows: usize,
    pub titles: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct HybridState {
    pub map: HashMap<String, AppCache>,
    pub global_mode: PanelMode,
}

impl HybridState {
    pub fn new(global_mode: PanelMode) -> Self { Self { map: HashMap::new(), global_mode } }
    fn key(exe: &str) -> String { exe.to_lowercase() }
    pub fn get_or_insert(&mut self, exe: &str, icon_name: &str, icon_file: PathBuf) -> &mut AppCache {
        let k = Self::key(exe);
        let global = self.global_mode;
        self.map.entry(k).or_insert_with(|| AppCache {
            exe: exe.to_string(),
            icon_name: icon_name.to_string(),
            icon_file,
            mode: match global { PanelMode::Task => AppMode::Task, _ => AppMode::Icon },
            windows: 0,
            titles: Vec::new(),
        })
    }
    pub fn separate(&mut self, exe: &str) { if let Some(a) = self.map.get_mut(&Self::key(exe)) { a.mode = AppMode::Task; } }
    pub fn group(&mut self, exe: &str) { if let Some(a) = self.map.get_mut(&Self::key(exe)) { a.mode = AppMode::Icon; } }
    pub fn toggle(&mut self, exe: &str) {
        if let Some(a) = self.map.get_mut(&Self::key(exe)) {
            a.mode = if a.mode == AppMode::Icon { AppMode::Task } else { AppMode::Icon };
        }
    }
    pub fn mode_for(&self, exe: &str) -> AppMode {
        self.map.get(&Self::key(exe)).map(|a| a.mode).unwrap_or(match self.global_mode { PanelMode::Task => AppMode::Task, _ => AppMode::Icon })
    }
    pub fn is_separate(&self, exe: &str) -> bool { self.mode_for(exe) == AppMode::Task }
    pub fn dots(&self, exe: &str) -> usize {
        self.map.get(&Self::key(exe)).map(|a| a.windows.min(3)).unwrap_or(0)
    }
    pub fn should_draw_tasks(&self, exe: &str) -> bool { self.is_separate(exe) }
    pub fn set_titles(&mut self, exe: &str, titles: Vec<String>) {
        if let Some(a) = self.map.get_mut(&Self::key(exe)) { a.windows = titles.len(); a.titles = titles; }
    }
    pub fn titles(&self, exe: &str) -> Vec<String> {
        self.map.get(&Self::key(exe)).map(|a| a.titles.clone()).unwrap_or_default()
    }
    /// Voce di menu tasto destro per questa app.
    /// Ritorna (etichetta, azione): "separate" o "group".
    pub fn context_action(&self, exe: &str) -> (&'static str, &'static str) {
        if self.is_separate(exe) { ("Raggruppa in icona", "group") } else { ("Separa in compiti", "separate") }
    }
}
