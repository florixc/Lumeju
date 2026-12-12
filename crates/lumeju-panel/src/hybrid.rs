//! Stato ibrido per-app.
use std::collections::HashMap;
use std::path::PathBuf;
use lumeju_common::config::PanelMode;
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum AppMode { Icon, Task }
#[derive(Debug, Clone)] pub struct AppCache { pub exe: String, pub icon_name: String, pub icon_file: PathBuf, pub mode: AppMode, pub windows: usize, pub titles: Vec<String>, }
#[derive(Debug, Clone)] pub struct HybridState { pub map: HashMap<String, AppCache>, pub global_mode: PanelMode, }
impl HybridState {
 pub fn new(g: PanelMode) -> Self { Self { map: HashMap::new(), global_mode: g } }
 fn key(e: &str) -> String { e.to_lowercase() }
 fn ensure(&mut self, e: &str) -> &mut AppCache { let k = Self::key(e); let g = self.global_mode; self.map.entry(k).or_insert_with(|| AppCache { exe: e.to_string(), icon_name: String::new(), icon_file: PathBuf::new(), mode: match g { PanelMode::Task => AppMode::Task, _ => AppMode::Icon }, windows: 0, titles: Vec::new() }) }
 pub fn get_or_insert(&mut self, e: &str, n: &str, f: PathBuf) -> &mut AppCache { let x = self.ensure(e); if !n.is_empty() { x.icon_name = n.to_string(); } if !f.as_os_str().is_empty() { x.icon_file = f; } x }
 pub fn separate(&mut self, e: &str) { self.ensure(e).mode = AppMode::Task; }
 pub fn group(&mut self, e: &str) { self.ensure(e).mode = AppMode::Icon; }
 pub fn mode_for(&self, e: &str) -> AppMode { self.map.get(&Self::key(e)).map(|a| a.mode).unwrap_or(match self.global_mode { PanelMode::Task => AppMode::Task, _ => AppMode::Icon }) }
 pub fn is_separate(&self, e: &str) -> bool { self.mode_for(e) == AppMode::Task }
 pub fn dots(&self, e: &str) -> usize { self.map.get(&Self::key(e)).map(|a| a.windows.min(3)).unwrap_or(0) }
 pub fn should_draw_tasks(&self, e: &str) -> bool { self.is_separate(e) }
 pub fn set_titles(&mut self, e: &str, t: Vec<String>) { let x = self.ensure(e); x.windows = t.len(); x.titles = t; }
 pub fn titles(&self, e: &str) -> Vec<String> { self.map.get(&Self::key(e)).map(|a| a.titles.clone()).unwrap_or_default() }
 pub fn context_action(&self, e: &str) -> (&'static str, &'static str) { if self.is_separate(e) { ("Raggruppa in icona", "group") } else { ("Separa in compiti", "separate") } }
}
