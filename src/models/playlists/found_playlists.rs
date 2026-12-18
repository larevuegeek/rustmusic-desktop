use std::collections::BTreeSet;

use crate::service::playlist::found_playlists::{FoundList, FoundLists};

/// La fenêtre « Playlists trouvées » d'une bibliothèque.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundPlaylists {
    pub library: i64,
    /// Absent tant que les listes se lisent.
    pub found: Option<FoundLists>,
    pub checked: BTreeSet<i64>,
    pub importing: bool,
}

impl FoundPlaylists {
    pub fn lists(&self) -> &[FoundList] {
        self.found.as_ref().map_or(&[], |f| &f.lists)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FoundPlaylistsMsg {
    /// Les listes de cette bibliothèque.
    Open(i64),
    Toggle(i64),
    Import,
    /// « Plus tard », la croix ou Échap.
    Close,
}
