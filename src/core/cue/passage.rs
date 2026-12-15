//! Les pistes virtuelles prêtes à être lues : leurs bornes et leurs tags, déposés avant la lecture.
//! Le moteur ne reçoit qu'un chemin ; il retrouve ici ce qu'il doit découper.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use crate::core::cue::model::FRAMES_PER_SECOND;
use crate::core::cue::virtual_path;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Passage {
    /// En trames de 1/75 s depuis le début du fichier ; `end` absente : fin du fichier.
    pub start: u64,
    pub end: Option<u64>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
}

impl Passage {
    /// Les bornes écrites par l'analyse : `{"cue":{"start":…,"end":…}}`.
    pub fn from_extra_tags(json: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(json).ok()?;
        let cue = value.get("cue")?;
        let start = cue.get("start")?.as_u64()?;
        let end = cue.get("end").and_then(|e| e.as_u64());
        if end.is_some_and(|e| e <= start) {
            return None;
        }
        Some(Self { start, end, ..Self::default() })
    }
}

/// Position d'une trame CUE dans un flux à `rate` unités par seconde, au plus proche : la fin
/// d'une piste et le début de la suivante tombent au même endroit.
pub fn position(frames: u64, rate: u64) -> u64 {
    ((frames as u128 * rate as u128 + FRAMES_PER_SECOND as u128 / 2) / FRAMES_PER_SECOND as u128) as u64
}

fn ready() -> &'static Mutex<HashMap<PathBuf, Passage>> {
    static READY: OnceLock<Mutex<HashMap<PathBuf, Passage>>> = OnceLock::new();
    READY.get_or_init(Default::default)
}

pub fn register(path: &Path, passage: Passage) {
    ready().lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_path_buf(), passage);
}

pub fn of(path: &Path) -> Option<Passage> {
    if !virtual_path::is_virtual_path(path) {
        return None;
    }
    ready().lock().unwrap_or_else(|e| e.into_inner()).get(path).cloned()
}
