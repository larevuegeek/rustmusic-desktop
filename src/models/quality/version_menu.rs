use crate::models::tracks::{Tier, TrackMenuAt};

/// Ancre du menu de l'album, et celle du titre en cours.
pub const ALBUM_VERSION: &str = "album.version";
pub const PLAYER_VERSION: &str = "player.version";

/// Ce dont on change la qualité.
#[derive(Debug, Clone, PartialEq)]
pub enum VersionScope {
    Album(String),
    /// Chemin de l'un des fichiers du titre.
    Song(String),
    Playing,
}

/// Le menu des qualités ouvert.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionMenu {
    pub at: TrackMenuAt,
    pub scope: VersionScope,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VersionMsg {
    Open(VersionScope, TrackMenuAt),
    Close,
    Pick(usize),
    Settings,
}

/// Une ligne du menu.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionOption {
    pub tier: Tier,
    /// « HR », « CD ».
    pub plate: String,
    pub name: String,
    pub detail: String,
    pub size: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionMenuView {
    pub title: String,
    pub hint: String,
    /// Menu de l'album : grandes lignes et réglage en pied.
    pub album: bool,
    pub options: Vec<VersionOption>,
    pub preferred: String,
}

/// La qualité d'un titre, sur sa ligne.
#[derive(Debug, Clone, PartialEq)]
pub struct VersionMark {
    pub tier: Tier,
    /// « HR », « CD ».
    pub plate: String,
    /// « 24/96 » ; le nom de la qualité quand le titre n'existe que dans celle-ci.
    pub text: String,
    /// Plusieurs qualités : la pastille ouvre le menu.
    pub several: bool,
    /// Montrée sans survol : pas la qualité de l'album.
    pub kept: bool,
}
