
// Lumeju panel ibrido - in memoria, si resetta al riavvio
use std::collections::HashMap;
use std::path::PathBuf;
use lumeju_common::config::PanelMode;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMode { Icon, Task }
#[derive(Clone, Debug)]
pub struct AppCache { pub exe: String, pub icon_name: String, pub icon_file: PathBuf, pub mode: AppMode, pub windows: usize }
pub struct HybridState { pub map: HashMap<String, AppCache>, pub global_mode: PanelMode }
impl HybridState {
    pub fn new(global_mode: PanelMode) -> Self { Self { map: HashMap::new(), global_mode } }
    pub fn get_or_insert(&mut self, exe: &str, icon_name: &str, icon_file: PathBuf) -> &mut AppCache {
        let mode = match self.global_mode { PanelMode::Task => AppMode::Task, _ => AppMode::Icon };
        self.map.entry(exe.to_string()).or_insert(AppCache { exe: exe.to_string(), icon_name: icon_name.to_string(), icon_file, mode, windows: 0 })
    }
    pub fn separate(&mut self, exe: &str) { if let Some(a) = self.map.get_mut(exe) { a.mode = AppMode::Task; } }
    pub fn group(&mut self, exe: &str) { if let Some(a) = self.map.get_mut(exe) { a.mode = AppMode::Icon; } }
    pub fn dots(&self, exe: &str) -> usize { self.map.get(exe).map(|a| a.windows.min(3)).unwrap_or(0) }
    pub fn should_draw_tasks(&self, exe: &str) -> bool {
        if self.global_mode == PanelMode::Icons { return false; }
        if self.global_mode == PanelMode::Task { return true; }
        self.map.get(exe).map(|a| a.mode == AppMode::Task).unwrap_or(false)
    }
}
