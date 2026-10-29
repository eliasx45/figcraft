//! What the canvas asks of its platform: file dialogs, the clipboard, links. FigCraft's own
//! preferences are read (theme, keymap, language) but never written: the standalone FigCraft
//! owns them. The few the embed keeps itself (the toolbar shown or hidden) go to its own file.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use figcraft_ui_egui::{DialogFuture, Services};
use serde_json::Value;

/// Links the canvas asked to open, for the host (it opens them in its own browser).
static URLS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The oldest link waiting for the host.
pub(crate) fn take_url() -> Option<String> {
    let mut urls = URLS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    (!urls.is_empty()).then(|| urls.remove(0))
}

/// FigCraft's settings folder (the desktop app's).
fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(all(unix, not(target_os = "macos")))]
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.map(|b| b.join("FigCraft"))
}

/// The person's FigCraft preferences (`state.json`'s `prefs`), read only, with the embed's own
/// kept ones over them.
pub(crate) fn read_prefs() -> Option<figcraft_engine::Prefs> {
    let dir = config_dir()?;
    let mut prefs = std::fs::read_to_string(dir.join("state.json")).ok().and_then(|t| prefs_of(&t)).unwrap_or_default();
    if let Ok(text) = std::fs::read_to_string(dir.join(EMBED_PREFS)) {
        kept_over(&mut prefs, &text);
    }
    Some(prefs)
}

/// The embed's own preferences file, next to FigCraft's `state.json`.
const EMBED_PREFS: &str = "embed.json";

/// The View toggles the embed keeps itself (FigCraft's are read only).
const EMBED_KEPT: &[&str] = &[figcraft_engine::cmd::view::TOOLBAR];

/// `text` (the embed's file: `{"view": {id: bool}}`) over `prefs`; anything else in it is ignored.
pub(crate) fn kept_over(prefs: &mut figcraft_engine::Prefs, text: &str) {
    let Ok(state) = serde_json::from_str::<Value>(text) else { return };
    for id in EMBED_KEPT {
        if let Some(on) = state.get("view").and_then(|v| v.get(*id)).and_then(Value::as_bool) {
            prefs.view.insert((*id).to_string(), on);
        }
    }
}

/// The embed's kept preferences as its file holds them.
pub(crate) fn kept_of(prefs: &figcraft_engine::Prefs) -> Value {
    let view: serde_json::Map<String, Value> =
        EMBED_KEPT.iter().filter_map(|id| prefs.view.get(*id).map(|on| ((*id).to_string(), Value::Bool(*on)))).collect();
    serde_json::json!({ "view": view })
}

pub(crate) fn prefs_of(text: &str) -> Option<figcraft_engine::Prefs> {
    let state: Value = serde_json::from_str(text).ok()?;
    serde_json::from_value(state.get("prefs")?.clone()).ok()
}

pub(crate) struct EmbedServices {
    clipboard: Option<arboard::Clipboard>,
}

impl EmbedServices {
    pub(crate) fn new() -> Self {
        Self { clipboard: arboard::Clipboard::new().ok() }
    }
}

fn picked(pick: impl Future<Output = Option<rfd::FileHandle>> + 'static) -> DialogFuture {
    Box::pin(async move { pick.await.map(|f| f.path().to_path_buf()) })
}

impl Services for EmbedServices {
    fn pick_open(&mut self, title: &str, exts: &[&str]) -> DialogFuture {
        picked(rfd::AsyncFileDialog::new().set_title(title).add_filter("Supported files", exts).pick_file())
    }
    fn pick_save(&mut self, title: &str, name: &str, exts: &[&str]) -> DialogFuture {
        picked(rfd::AsyncFileDialog::new().set_title(title).set_file_name(name).add_filter("File", exts).save_file())
    }
    fn pick_folder(&mut self, title: &str) -> DialogFuture {
        picked(rfd::AsyncFileDialog::new().set_title(title).pick_folder())
    }
    fn clipboard_set_text(&mut self, s: &str) {
        if let Some(c) = self.clipboard.as_mut() {
            let _ = c.set_text(s.to_string());
        }
    }
    fn clipboard_get_text(&mut self) -> Option<String> {
        self.clipboard.as_mut()?.get_text().ok()
    }
    fn clipboard_get_html(&mut self) -> Option<String> {
        self.clipboard.as_mut()?.get().html().ok()
    }
    fn clipboard_set_png(&mut self, w: u32, h: u32, rgba: &[u8]) {
        if let Some(c) = self.clipboard.as_mut() {
            let _ = c.set_image(arboard::ImageData { width: w as usize, height: h as usize, bytes: std::borrow::Cow::Borrowed(rgba) });
        }
    }
    fn clipboard_get_image(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        let img = self.clipboard.as_mut()?.get_image().ok()?;
        let (w, h) = (u32::try_from(img.width).ok()?, u32::try_from(img.height).ok()?);
        // Refuse absurd sizes (and mismatched buffers) rather than allocate.
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 100_000_000 || img.bytes.len() != (w as usize) * (h as usize) * 4 {
            return None;
        }
        Some((w, h, img.bytes.into_owned()))
    }
    fn save_prefs(&mut self, prefs: &figcraft_engine::Prefs) {
        let Some(dir) = config_dir() else { return };
        let (path, tmp) = (dir.join(EMBED_PREFS), dir.join(format!("{EMBED_PREFS}.tmp")));
        let text = kept_of(prefs).to_string();
        // Written beside and renamed over, so a crash never leaves half a file.
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&tmp, text)).and_then(|()| std::fs::rename(&tmp, &path)) {
            log::warn!("embed preferences: {}: {e}", path.display());
        }
    }
    fn open_url(&mut self, url: &str) {
        URLS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(url.to_string());
    }
    fn reveal_path(&mut self, path: &Path) {
        #[cfg(target_os = "macos")]
        if let Err(e) = std::process::Command::new("open").arg("-R").arg(path).spawn() {
            log::warn!("show in Finder: {}: {e}", path.display());
        }
        #[cfg(not(target_os = "macos"))]
        let _ = path;
    }
}
