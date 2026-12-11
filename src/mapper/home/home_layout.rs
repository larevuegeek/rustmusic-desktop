//! La grille de l'accueil : colonnes, tailles des blocs, placement ligne par ligne, règles
//! de dépôt et hauteur aimantée. Sans interface ; le serveur web reprend la même logique.

use crate::mapper::home::WIDGETS;
use std::collections::BTreeMap;

/// Largeur d'un bloc, en colonnes de la grille.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    S,
    M,
    L,
    Xl,
}

impl Size {
    pub const ALL: [Size; 4] = [Size::S, Size::M, Size::L, Size::Xl];

    /// Colonnes occupées : S 1, M 2, L 3, XL toute la ligne ; jamais plus que `cols`.
    pub fn span(self, cols: u8) -> u8 {
        let span = match self {
            Size::S => 1,
            Size::M => 2,
            Size::L => 3,
            Size::Xl => cols,
        };
        span.min(cols).max(1)
    }

    /// La taille qui occupe `span` colonnes : la ligne entière devient XL.
    pub fn from_span(span: u8, cols: u8) -> Size {
        match span {
            s if s >= cols => Size::Xl,
            0 | 1 => Size::S,
            2 => Size::M,
            _ => Size::L,
        }
    }

    /// Valeur enregistrée : `"S"`, `"M"`, `"L"`, `"XL"`.
    pub fn key(self) -> &'static str {
        match self {
            Size::S => "S",
            Size::M => "M",
            Size::L => "L",
            Size::Xl => "XL",
        }
    }

    pub fn parse(value: &str) -> Option<Size> {
        Size::ALL.into_iter().find(|s| s.key() == value)
    }
}

/// Taille de chaque bloc, complète (un bloc absent prend sa taille par défaut).
pub type Sizes = BTreeMap<&'static str, Size>;
/// Hauteurs choisies à la main, en pixels logiques ; absente = automatique.
pub type Heights = BTreeMap<&'static str, u32>;

pub const MIN_HEIGHT: f32 = 140.;
pub const MAX_HEIGHT: f32 = 2000.;
const HEIGHT_STEP: f32 = 20.;
const SNAP: f32 = 28.;

/// Taille d'un bloc dans la disposition par défaut, « En bandes » : toute la ligne (#87).
pub fn default_size(_key: &str) -> Size {
    Size::Xl
}

fn widget_key(key: &str) -> Option<&'static str> {
    WIDGETS.iter().find(|w| w.0 == key).map(|w| w.0)
}

/// `home_sizes` lu avec tolérance : JSON illisible, bloc ou taille inconnus → défaut.
pub fn parse_sizes(saved: Option<&str>) -> Sizes {
    let saved: BTreeMap<String, String> = saved.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
    WIDGETS
        .iter()
        .map(|(key, _)| (*key, saved.get(*key).and_then(|v| Size::parse(v)).unwrap_or_else(|| default_size(key))))
        .collect()
}

pub fn sizes_json(sizes: &Sizes) -> String {
    let map: BTreeMap<&str, &str> = sizes.iter().map(|(k, s)| (*k, s.key())).collect();
    serde_json::to_string(&map).unwrap_or_default()
}

/// `home_heights` lu avec tolérance : bornées à [140, 2000], clés inconnues ignorées.
pub fn parse_heights(saved: Option<&str>) -> Heights {
    let saved: BTreeMap<String, f64> = saved.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
    saved
        .into_iter()
        .filter_map(|(k, h)| Some((widget_key(&k)?, (h as f32).clamp(MIN_HEIGHT, MAX_HEIGHT).round() as u32)))
        .collect()
}

pub fn heights_json(heights: &Heights) -> String {
    serde_json::to_string(heights).unwrap_or_default()
}

/// Colonnes d'après la largeur de la zone de contenu (px logiques).
pub fn columns(content_width: f32) -> u8 {
    match content_width {
        w if w < 640. => 1,
        w if w < 1100. => 2,
        w if w < 1700. => 3,
        _ => 4,
    }
}

/// Écart entre blocs : 18 px (1 col), 22 px (2), 28 px (3–4).
pub fn gap(cols: u8) -> f32 {
    match cols {
        0 | 1 => 18.,
        2 => 22.,
        _ => 28.,
    }
}

/// Un bloc placé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub key: &'static str,
    pub span: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Block(Cell),
    /// Place restante d'une ligne, après le bloc `after` (mode Personnaliser).
    Free { span: u8, after: &'static str },
}

/// Les lignes : un bloc passe à la ligne quand il ne tient plus dans la ligne en cours.
pub fn rows(keys: &[&'static str], sizes: &Sizes, cols: u8) -> Vec<Vec<Cell>> {
    let mut rows: Vec<Vec<Cell>> = Vec::new();
    let mut used = 0;
    for key in keys {
        let span = sizes.get(key).copied().unwrap_or_else(|| default_size(key)).span(cols);
        if used + span > cols || rows.is_empty() {
            rows.push(Vec::new());
            used = 0;
        }
        rows.last_mut().unwrap().push(Cell { key, span });
        used += span;
    }
    rows
}

/// Range les blocs ligne par ligne, dans l'ordre choisi. `fill` (affichage) : le dernier
/// bloc d'une ligne incomplète la comble ; sinon la place restante devient un `Free`.
pub fn place(keys: &[&'static str], sizes: &Sizes, cols: u8, fill: bool) -> Vec<Slot> {
    let mut slots = Vec::new();
    for mut row in rows(keys, sizes, cols) {
        let used: u8 = row.iter().map(|c| c.span).sum();
        let rest = cols.saturating_sub(used);
        if rest > 0 && fill {
            row.last_mut().unwrap().span += rest;
        }
        let after = row.last().unwrap().key;
        slots.extend(row.into_iter().map(Slot::Block));
        if rest > 0 && !fill {
            slots.push(Slot::Free { span: rest, after });
        }
    }
    slots
}

/// Où un bloc est lâché.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropAt {
    /// Dans un espace libre, après `after`.
    Free { after: &'static str },
    /// À gauche (`before`) ou à droite d'un bloc.
    Beside { target: &'static str, before: bool },
    /// Au-dessus (`before`) ou au-dessous d'un bloc seul en pleine largeur.
    Between { target: &'static str, before: bool },
}

/// Largeur de la ligne qui contient `key` (sans le bloc glissé), et ses blocs.
fn row_of(rows: &[Vec<Cell>], key: &str) -> Option<Vec<Cell>> {
    rows.iter().find(|r| r.iter().any(|c| c.key == key)).cloned()
}

/// Le nouvel ordre et les nouvelles tailles après un dépôt, toujours calculés depuis les
/// tailles du début du glisser.
pub fn drop(
    order: &[&'static str],
    sizes: &Sizes,
    hidden: &[String],
    dragged: &'static str,
    at: DropAt,
    cols: u8,
) -> (Vec<&'static str>, Sizes) {
    let mut sizes = sizes.clone();
    let mut order: Vec<&'static str> = order.iter().copied().filter(|k| *k != dragged).collect();
    let visible: Vec<&'static str> = order.iter().copied().filter(|k| !hidden.iter().any(|h| h == k)).collect();
    let rows = rows(&visible, &sizes, cols);
    let span = sizes.get(dragged).copied().unwrap_or_else(|| default_size(dragged)).span(cols);
    let width = |row: &[Cell]| row.iter().map(|c| c.span).sum::<u8>();
    let (target, after) = match at {
        DropAt::Free { after } => {
            let place = row_of(&rows, after).map_or(cols, |r| cols.saturating_sub(width(&r))).max(1);
            sizes.insert(dragged, Size::from_span(place, cols));
            (after, true)
        }
        DropAt::Beside { target, before } => {
            if let Some(row) = row_of(&rows, target) {
                let place = cols.saturating_sub(width(&row));
                if place >= 1 {
                    sizes.insert(dragged, Size::from_span(span.min(place), cols));
                } else if let Some(widest) = row.iter().filter(|c| c.span > 1).fold(None::<Cell>, |w, c| match w {
                    Some(w) if w.span >= c.span => Some(w),
                    _ => Some(*c),
                }) {
                    // Ligne pleine : le plus large cède une colonne au bloc glissé.
                    sizes.insert(widest.key, Size::from_span(widest.span - 1, cols));
                    sizes.insert(dragged, Size::S);
                }
            }
            (target, !before)
        }
        DropAt::Between { target, before } => {
            sizes.insert(dragged, Size::Xl);
            (target, !before)
        }
    };
    let at = order.iter().position(|k| *k == target).map_or(order.len(), |i| if after { i + 1 } else { i });
    order.insert(at, dragged);
    (order, sizes)
}

/// Hauteur tirée : 140 minimum, pas de 20 px, aimantée (±28 px) à la hauteur d'un voisin.
pub fn resized_height(start: f32, dy: f32, neighbours: &[f32]) -> f32 {
    let raw = start + dy;
    let snap = neighbours
        .iter()
        .copied()
        .filter(|n| (raw - n).abs() <= SNAP)
        .min_by(|a, b| (raw - a).abs().total_cmp(&(raw - b).abs()));
    snap.unwrap_or((raw / HEIGHT_STEP).round() * HEIGHT_STEP).clamp(MIN_HEIGHT, MAX_HEIGHT)
}

/// Une disposition toute faite : ordre, tailles, blocs masqués.
pub struct Preset {
    pub key: &'static str,
    pub label: &'static str,
    pub order: [&'static str; 8],
    pub sizes: [Size; 8],
    pub hidden: &'static [&'static str],
}

pub const PRESETS: [Preset; 4] = [
    Preset {
        key: "rows",
        label: "home.layout_rows",
        order: ["resume", "for_you", "custom_mixes", "decades", "playlists", "genres", "recently_added", "recently_played"],
        sizes: [Size::Xl; 8],
        hidden: &[],
    },
    Preset {
        key: "balanced",
        label: "home.layout_balanced",
        order: ["resume", "for_you", "custom_mixes", "decades", "playlists", "genres", "recently_added", "recently_played"],
        sizes: [Size::Xl, Size::Xl, Size::M, Size::M, Size::L, Size::S, Size::Xl, Size::Xl],
        hidden: &[],
    },
    Preset {
        key: "dashboard",
        label: "home.layout_dashboard",
        order: ["resume", "genres", "for_you", "custom_mixes", "decades", "playlists", "recently_added", "recently_played"],
        sizes: [Size::L, Size::S, Size::Xl, Size::M, Size::M, Size::M, Size::M, Size::Xl],
        hidden: &[],
    },
    Preset {
        key: "clean",
        label: "home.layout_clean",
        order: ["resume", "for_you", "recently_added", "playlists", "custom_mixes", "decades", "genres", "recently_played"],
        sizes: [Size::Xl; 8],
        hidden: &["custom_mixes", "decades", "genres", "recently_played"],
    },
];

impl Preset {
    pub fn sizes(&self) -> Sizes {
        self.order.iter().copied().zip(self.sizes).collect()
    }

    /// L'état courant est cette disposition (ordre, tailles et blocs masqués).
    pub fn matches(&self, order: &[&str], sizes: &Sizes, hidden: &[String]) -> bool {
        order == self.order
            && self.order.iter().zip(self.sizes).all(|(k, s)| sizes.get(k) == Some(&s))
            && hidden.len() == self.hidden.len()
            && self.hidden.iter().all(|h| hidden.iter().any(|k| k == h))
    }
}

pub fn preset(key: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.key == key)
}
