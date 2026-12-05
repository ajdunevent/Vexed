use crate::assets::{RESOURCE_BASE, list_resource, read_resource};
use gtk::glib;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use vexed::core::game::PackProgress;
use vexed::packs::{Pack, PackError, write_ini};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub piece_move_animation: bool,
    pub gravity_animation: bool,
    pub erase_animation: bool,
    pub transitions: bool,
    pub show_intro: bool,
    /// Replaced by `show_intro`; read once to migrate older settings files.
    #[serde(skip_serializing)]
    skip_intro: bool,
    pub block_set: String,
    pub current_pack: String,
    pub window_width: i32,
    pub window_height: i32,
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            piece_move_animation: true,
            gravity_animation: true,
            erase_animation: true,
            transitions: true,
            show_intro: true,
            skip_intro: false,
            block_set: "vexed".into(),
            current_pack: "Classic Levels".into(),
            window_width: 420,
            window_height: 760,
            maximized: false,
        }
    }
}

fn data_dir() -> PathBuf {
    glib::user_data_dir().join("vexed")
}

fn user_pack_dir() -> PathBuf {
    data_dir().join("packs")
}

fn load_json<T: for<'de> Deserialize<'de> + Default>(name: &str) -> T {
    std::fs::read(data_dir().join(name))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_json<T: Serialize>(name: &str, value: &T) {
    let dir = data_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(json) = serde_json::to_vec_pretty(value) else {
        return;
    };
    let tmp = dir.join(format!("{name}.tmp"));
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(tmp, dir.join(name));
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut s: Self = load_json("settings.json");
        if s.skip_intro {
            s.show_intro = false;
            s.skip_intro = false;
        }
        s
    }

    pub fn save(&self) {
        save_json("settings.json", self);
    }
}

pub type ProgressMap = HashMap<String, PackProgress>;

pub fn load_progress() -> ProgressMap {
    load_json("progress.json")
}

pub fn save_progress(progress: &ProgressMap) {
    save_json("progress.json", progress);
}

pub struct PackEntry {
    pub pack: Pack,
    pub bundled: bool,
    pub path: Option<PathBuf>,
}

impl PackEntry {
    pub fn name(&self) -> &str {
        &self.pack.name
    }
}

/// Listed packs come first in this order; others follow by name.
const PACK_ORDER: &[&str] = &[
    "Classic Levels",
    "Classic II Levels",
    "Children's Pack",
    "Variety Pack",
    "Variety II Pack",
    "Twister Levels",
    "Confusion Pack",
    "Panic Pack",
    "Impossible Pack",
];

fn pack_sort_key(name: &str) -> (usize, u32, String) {
    if let Some(i) = PACK_ORDER.iter().position(|p| *p == name) {
        return (i, 0, String::new());
    }
    let number = name
        .strip_prefix("Variety ")
        .and_then(|r| r.strip_suffix(" Pack"))
        .and_then(|n| n.parse().ok())
        .unwrap_or(u32::MAX);
    (PACK_ORDER.len(), number, name.to_lowercase())
}

pub fn load_library() -> Vec<PackEntry> {
    let mut entries = Vec::new();
    let dir = format!("{RESOURCE_BASE}/packs/");
    for file in list_resource(&dir) {
        let Some(name) = file.strip_suffix(".ini") else {
            continue;
        };
        let Some(bytes) = read_resource(&format!("{dir}{file}")) else {
            continue;
        };
        if let Ok(pack) = Pack::parse(name, &bytes) {
            entries.push(PackEntry {
                pack,
                bundled: true,
                path: None,
            });
        }
    }
    entries.sort_by_key(|e| pack_sort_key(e.name()));
    let mut user = Vec::new();
    if let Ok(read) = std::fs::read_dir(user_pack_dir()) {
        for entry in read.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "ini") {
                continue;
            }
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if entries.iter().any(|e| e.name() == name) {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path)
                && let Ok(pack) = Pack::parse(&name, &bytes)
            {
                user.push(PackEntry {
                    pack,
                    bundled: false,
                    path: Some(path),
                });
            }
        }
    }
    user.sort_by_key(|e| e.name().to_lowercase());
    entries.extend(user);
    entries
}

#[derive(Debug)]
pub enum ImportError {
    Read(std::io::Error),
    Parse(PackError),
    Exists(String),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Read(e) => write!(f, "{e}"),
            ImportError::Parse(e) => write!(f, "{e}"),
            ImportError::Exists(n) => write!(f, "A level pack named “{n}” is already installed"),
        }
    }
}

/// Imported packs are stored as .ini whatever their source format.
pub fn import_pack(
    name: &str,
    bytes: &[u8],
    existing: &[PackEntry],
) -> Result<PackEntry, ImportError> {
    let pack = Pack::parse(name, bytes).map_err(ImportError::Parse)?;
    if existing.iter().any(|e| e.name() == name) {
        return Err(ImportError::Exists(name.to_string()));
    }
    let dir = user_pack_dir();
    std::fs::create_dir_all(&dir).map_err(ImportError::Read)?;
    let path = dir.join(format!("{name}.ini"));
    std::fs::write(&path, write_ini(&pack)).map_err(ImportError::Read)?;
    Ok(PackEntry {
        pack,
        bundled: false,
        path: Some(path),
    })
}

pub fn delete_pack(entry: &PackEntry) -> std::io::Result<()> {
    match &entry.path {
        Some(p) => std::fs::remove_file(p),
        None => Ok(()),
    }
}
