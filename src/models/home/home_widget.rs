use crate::mapper::home::Size;

/// Un bloc de l'accueil placé dans la grille.
#[derive(Debug, Clone)]
pub struct HomeWidget {
    pub key: &'static str,
    pub label: String,
    /// Taille choisie (S, M, L, XL).
    pub size: Size,
    /// Colonnes occupées, et colonnes de la grille.
    pub span: u8,
    pub cols: u8,
    /// Largeur du contenu, en pixels logiques.
    pub width: f32,
    /// Hauteur choisie à la main.
    pub height: Option<u32>,
    /// Seul sur sa ligne et en pleine largeur : on dépose au-dessus ou au-dessous.
    pub alone: bool,
    /// Rang dans `WIDGETS` : clé de glisser-déposer.
    pub index: u64,
    /// Sous-titre affiché ; `None` : le bloc n'en a pas.
    pub subtitle: Option<bool>,
}

impl HomeWidget {
    /// Présentation : 0 étroite (< 448 px), 1 moyenne (< 896), 2 large, 3 très large (≥ 1 280).
    pub fn tier(&self) -> u8 {
        match self.width {
            w if w < 448. => 0,
            w if w < 896. => 1,
            w if w < 1280. => 2,
            _ => 3,
        }
    }

    /// Éléments d'au moins `min` px, séparés de `gap`, qui tiennent sur une ligne.
    pub fn fit(&self, min: f32, gap: f32) -> usize {
        (((self.width + gap) / (min + gap)).floor() as usize).max(1)
    }
}

/// Une case de la grille : un bloc, ou une place libre (mode Personnaliser).
#[derive(Debug, Clone)]
pub enum HomeCell {
    Block(HomeWidget),
    Free { span: u8, after: &'static str, index: u64 },
}

impl HomeCell {
    pub fn key(&self) -> String {
        match self {
            HomeCell::Block(w) => w.key.to_string(),
            HomeCell::Free { after, .. } => format!("free:{after}"),
        }
    }
}

/// La grille de l'accueil.
#[derive(Debug, Clone)]
pub struct HomeGrid {
    pub cols: u8,
    pub cells: Vec<HomeCell>,
}
