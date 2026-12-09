//! Paroles à imprimer ou à télécharger : lignes retenues, mise en page gardée, aperçu.

use crate::core::audio_lyrics::print_page::{stanzas, PrintLine};
use crate::models::app::{Choice, Msg};
use crate::models::player::*;
use karbon_ui::intl::t;

impl PrintSize {
    pub const ALL: [PrintSize; 4] = [PrintSize::Small, PrintSize::Medium, PrintSize::Large, PrintSize::Karaoke];

    /// Corps du texte imprimé, en points.
    pub fn pt(self) -> u8 {
        match self {
            PrintSize::Small => 12,
            PrintSize::Medium => 16,
            PrintSize::Large => 22,
            PrintSize::Karaoke => 32,
        }
    }

    fn key(self) -> &'static str {
        match self {
            PrintSize::Small => "small",
            PrintSize::Medium => "medium",
            PrintSize::Large => "large",
            PrintSize::Karaoke => "karaoke",
        }
    }

    pub fn label(self) -> String {
        t(&format!("lyrics.print_size_{}", self.key()))
    }
}

impl PrintLayout {
    /// Lit le réglage `lyrics_print` (`size=large;align=center;columns=2;hide=album,cover`).
    pub fn parse(value: &str) -> Self {
        let mut l = Self::default();
        for (k, v) in value.split(';').filter_map(|p| p.split_once('=')) {
            match k.trim() {
                "size" => l.size = PrintSize::ALL.into_iter().find(|s| s.key() == v.trim()).unwrap_or(l.size),
                "align" => l.centered = v.trim() == "center",
                "columns" => l.columns = if v.trim() == "2" { 2 } else { 1 },
                "hide" => {
                    for part in v.split(',').map(str::trim) {
                        match part {
                            "title" => l.title = false,
                            "artist" => l.artist = false,
                            "album" => l.album = false,
                            "cover" => l.cover = false,
                            "translation" => l.translation = false,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        l
    }

    pub fn encode(&self) -> String {
        let hidden: Vec<&str> = [("title", self.title), ("artist", self.artist), ("album", self.album), ("cover", self.cover), ("translation", self.translation)]
            .into_iter()
            .filter(|(_, on)| !on)
            .map(|(k, _)| k)
            .collect();
        format!(
            "size={};align={};columns={};hide={}",
            self.size.key(),
            if self.centered { "center" } else { "left" },
            self.columns,
            hidden.join(",")
        )
    }

    pub fn toggle(&mut self, part: PrintPart) {
        let flag = match part {
            PrintPart::Title => &mut self.title,
            PrintPart::Artist => &mut self.artist,
            PrintPart::Album => &mut self.album,
            PrintPart::Cover => &mut self.cover,
            PrintPart::Translation => &mut self.translation,
        };
        *flag = !*flag;
    }
}

/// Lignes à imprimer : les lignes synchronisées si elles portent des traductions ou faute de
/// texte brut, sinon le texte brut (couplets mieux découpés).
pub fn print_lines(l: &LyricsState) -> Vec<PrintLine> {
    let translated = l.lines.iter().any(|x| !x.translation.is_empty());
    match &l.plain {
        Some(plain) if !translated && !plain.trim().is_empty() => plain.lines().map(|x| (x.to_string(), Vec::new())).collect(),
        _ => l.lines.iter().map(|x| (x.text.clone(), x.translation.clone())).collect(),
    }
}

/// Album et année, l'un ou l'autre ou les deux.
pub fn album_line(album: Option<&str>, year: Option<&str>) -> Option<String> {
    let album = album.map(str::trim).filter(|a| !a.is_empty());
    let year = year.map(str::trim).filter(|y| !y.is_empty()).map(|y| y.get(..4).unwrap_or(y));
    match (album, year) {
        (Some(a), Some(y)) => Some(format!("{a} ({y})")),
        (Some(a), None) => Some(a.to_string()),
        (None, Some(y)) => Some(y.to_string()),
        (None, None) => None,
    }
}

/// Échelle de l'aperçu : 316 px de large pour les 794 px d'une page A4.
const PREVIEW_SCALE: f32 = 316. / 794.;

/// Une ligne de l'aperçu : texte, traduction ; texte vide entre deux couplets.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewRow {
    pub text: String,
    pub translation: bool,
}

impl LyricsPrintState {
    /// L'aperçu en une ou deux colonnes, coupées entre deux couplets vers la moitié.
    pub fn preview_columns(&self) -> Vec<Vec<PreviewRow>> {
        let translations = self.translations_shown();
        let blocks: Vec<Vec<PreviewRow>> = stanzas(&self.lines)
            .into_iter()
            .map(|s| {
                s.iter()
                    .flat_map(|(text, tr)| {
                        std::iter::once(PreviewRow { text: text.trim().to_string(), translation: false })
                            .chain(tr.iter().filter(|_| translations).map(|x| PreviewRow { text: x.trim().to_string(), translation: true }))
                    })
                    .collect()
            })
            .collect();
        let total: usize = blocks.iter().map(Vec::len).sum();
        let mut columns = vec![Vec::new()];
        let mut seen = 0;
        for block in blocks {
            if self.layout.columns > 1 && columns.len() == 1 && seen > 0 && seen * 2 >= total {
                columns.push(Vec::new());
            }
            seen += block.len();
            let col = columns.last_mut().expect("au moins une colonne");
            if !col.is_empty() {
                col.push(PreviewRow { text: String::new(), translation: false });
            }
            col.extend(block);
        }
        columns
    }

    pub fn translations_shown(&self) -> bool {
        self.has_translation && self.layout.translation
    }

    pub fn shows_title(&self) -> bool {
        self.layout.title && !self.title.is_empty()
    }

    pub fn shown_artist(&self) -> Option<&str> {
        self.artist.as_deref().filter(|_| self.layout.artist)
    }

    pub fn shown_album(&self) -> Option<&str> {
        self.album.as_deref().filter(|_| self.layout.album)
    }

    pub fn shown_cover(&self) -> Option<&String> {
        self.cover.as_ref().filter(|_| self.layout.cover)
    }

    pub fn has_header(&self) -> bool {
        self.shows_title() || self.shown_artist().is_some() || self.shown_album().is_some() || self.shown_cover().is_some()
    }

    pub fn sizes(&self) -> Vec<(PrintSize, String, bool)> {
        PrintSize::ALL.into_iter().map(|s| (s, s.label(), s == self.layout.size)).collect()
    }

    pub fn align_choices(&self) -> Vec<Choice> {
        [(false, "lucide:align-left", "lyrics.print_align_left"), (true, "lucide:align-center", "lyrics.print_align_center")]
            .into_iter()
            .map(|(centered, icon, key)| Choice {
                label: t(key),
                icon: icon.into(),
                active: self.layout.centered == centered,
                msg: Msg::LyricsPrint(LyricsPrintMsg::Centered(centered)),
                icon_only: true,
            })
            .collect()
    }

    pub fn column_choices(&self) -> Vec<Choice> {
        [(1u8, "lucide:rectangle-vertical", "lyrics.print_one_column"), (2, "lucide:columns-2", "lyrics.print_two_columns")]
            .into_iter()
            .map(|(n, icon, key)| Choice {
                label: t(key),
                icon: icon.into(),
                active: self.layout.columns == n,
                msg: Msg::LyricsPrint(LyricsPrintMsg::Columns(n)),
                icon_only: true,
            })
            .collect()
    }

    /// Cases à cocher : élément, libellé, coché ; seulement ce que le morceau a.
    pub fn parts(&self) -> Vec<(PrintPart, String, bool)> {
        let l = &self.layout;
        [
            (PrintPart::Title, "lyrics.print_show_title", l.title, true),
            (PrintPart::Artist, "lyrics.print_show_artist", l.artist, self.artist.is_some()),
            (PrintPart::Album, "lyrics.print_show_album", l.album, self.album.is_some()),
            (PrintPart::Cover, "lyrics.print_show_cover", l.cover, self.cover.is_some()),
            (PrintPart::Translation, "lyrics.print_show_translation", l.translation, self.has_translation),
        ]
        .into_iter()
        .filter(|p| p.3)
        .map(|(part, key, on, _)| (part, t(key), on))
        .collect()
    }

    /// Aperçu : la feuille A4 réduite (316 px pour 210 mm) ; écart entre deux couplets.
    pub fn gap_px(&self) -> f32 {
        f32::from(self.layout.size.pt()) * 4. / 3. * PREVIEW_SCALE * 0.85
    }
}

#[cfg(test)]
mod tests;
