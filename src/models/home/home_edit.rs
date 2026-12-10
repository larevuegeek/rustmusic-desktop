use crate::mapper::home::{Heights, Sizes};

/// Une disposition complète de l'accueil, pour annuler et rétablir.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeSnapshot {
    pub order: Vec<&'static str>,
    pub sizes: Sizes,
    pub hidden: Vec<String>,
    /// « Récemment joués » affiché (réglage d'Apparence).
    pub recent: bool,
    pub heights: Heights,
    /// Blocs dont le sous-titre est masqué.
    pub bare: Vec<String>,
}

/// Un redimensionnement en cours : bloc, colonnes et hauteur au départ.
#[derive(Debug, Clone, Copy)]
pub struct HomeResize {
    pub key: &'static str,
    pub span: u8,
    pub height: f32,
    /// Largeur d'une colonne plus l'écart, en pixels logiques.
    pub pitch: f32,
}

/// Le mode « Personnaliser » : historique et geste en cours.
#[derive(Debug, Clone, Default)]
pub struct HomeEdit {
    pub undo: Vec<HomeSnapshot>,
    pub redo: Vec<HomeSnapshot>,
    pub resize: Option<HomeResize>,
    /// Tailles et hauteurs pendant un geste, écrites au relâchement.
    pub live_sizes: Option<Sizes>,
    pub live_heights: Option<Heights>,
    /// Le geste montre sa bulle : « M · 2 col. » ou « Hauteur 480 px ».
    pub bubble: Option<(&'static str, String)>,
    /// Bloc tout juste réaffiché, mis en lumière.
    pub glow: Option<&'static str>,
}
