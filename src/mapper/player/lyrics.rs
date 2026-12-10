use crate::app::music_app::MusicApp;

/// D'où vient le texte affiché.
#[derive(Debug, PartialEq, Eq)]
pub enum LyricsOrigin {
    /// Un fichier posé à côté du morceau, par son extension.
    File(&'static str),
    /// Une autre source, par la clé de son libellé.
    Source(&'static str),
}

/// `from_words_file` : le texte affiché sort du fichier mot à mot posé à côté.
pub fn lyrics_origin_of(source: &str, from_words_file: bool) -> Option<LyricsOrigin> {
    use crate::core::audio_lyrics::sidecar::{LRC_EXT, LYRICSFILE_EXT};
    if from_words_file {
        return Some(LyricsOrigin::File(LYRICSFILE_EXT));
    }
    match source {
        "sidecar" => Some(LyricsOrigin::File(LRC_EXT)),
        "embedded" => Some(LyricsOrigin::Source("mini.src_embedded")),
        "lrclib" => Some(LyricsOrigin::Source("mini.src_lrclib")),
        "manual" => Some(LyricsOrigin::Source("mini.src_manual")),
        "server" => Some(LyricsOrigin::Source("mini.src_server")),
        _ => None,
    }
}

/// Source à nommer : LRCLIB pour ses mots posés sur les lignes du fichier, quand ils s'affichent.
pub fn lyrics_source_shown(source: &str, words_online: bool, words: bool) -> &str {
    if words_online && words { "lrclib" } else { source }
}

/// Sans pochette, un dégradé choisi par le chemin (`bg-linear-to-br`,
/// trois teintes Tailwind à 40 %, 30 %, 40 %).
pub fn lyrics_fallback(path: Option<&str>) -> Vec<karbon_ui::ui::prelude::Background> {
    use karbon_ui::ui::prelude::{Color, GradientStop, LinearGradient};
    const PALETTES: [[(u8, u8, u8); 3]; 6] = [
        [(4, 120, 87), (19, 78, 74), (22, 78, 99)],
        [(109, 40, 217), (88, 28, 135), (112, 26, 117)],
        [(190, 18, 60), (131, 24, 67), (127, 29, 29)],
        [(180, 83, 9), (124, 45, 18), (127, 29, 29)],
        [(29, 78, 216), (49, 46, 129), (88, 28, 135)],
        [(4, 120, 87), (20, 83, 45), (54, 83, 20)],
    ];
    let p = match path {
        Some(p) => PALETTES[p.chars().map(|c| c as usize).sum::<usize>() % 6],
        None => [(6, 78, 59), (76, 29, 149), (30, 58, 138)],
    };
    let c = |(r, g, b): (u8, u8, u8), a: u8| Color::rgba(r, g, b, a);
    // `to bottom right` : 135° en CSS, 45° pour l'API (0 vers la droite).
    vec![LinearGradient::new(
        45.,
        [
            GradientStop { position: 0., color: c(p[0], 102) },
            GradientStop { position: 0.5, color: c(p[1], 77) },
            GradientStop { position: 1., color: c(p[2], 102) },
        ],
    )
    .into()]
}

impl crate::models::player::LyricsState {
    /// Le message d'erreur du chargement, vide sans erreur.
    pub fn error_text(&self) -> &str {
        self.error.as_deref().unwrap_or_default()
    }

    /// Les paroles non synchronisées, quand il y en a.
    pub fn plain_text(&self) -> Option<&str> {
        self.plain.as_deref().filter(|p| !p.is_empty())
    }
}

impl MusicApp {
    /// Les mots sont suivis : il y en a, et le réglage le veut.
    pub fn lyrics_words(&self) -> bool {
        !self.views.lyrics.words.is_empty() && self.setting_or_default("lyrics_word_sync") == "true"
    }

    /// D'où viennent les paroles affichées : le fichier réellement lu, par son extension, sinon
    /// la source (tags, LRCLIB…).
    pub fn lyrics_origin(&self) -> Option<String> {
        let ly = &self.views.lyrics;
        let words = self.lyrics_words();
        let online = ly.words_online && words;
        let source = lyrics_source_shown(&ly.source, ly.words_online, words);
        Some(match lyrics_origin_of(source, !online && ly.words_file && (words || ly.lines_from_words))? {
            LyricsOrigin::File(ext) => karbon_ui::intl::t("mini.src_file").replace("{ext}", &format!(".{ext}")),
            LyricsOrigin::Source(key) => karbon_ui::intl::t(key),
        })
    }

    /// Bulle du bouton enregistrer : les mots trouvés sur LRCLIB vont dans un `.lyricsfile.yaml`.
    pub fn lyrics_save_title(&self) -> String {
        use karbon_ui::intl::t;
        match self.views.lyrics.words_online {
            true => format!("{} · {} (.lyricsfile.yaml)", t("lyrics.words_found"), t("lyrics.save")),
            false => t("lyrics.save"),
        }
    }

    /// Sous « Pas de paroles » : rien de trouvé, ou du texte brut masqué par les réglages.
    pub fn lyrics_empty_desc(&self) -> String {
        karbon_ui::intl::t(if self.views.lyrics.plain_hidden { "lyrics.plain_hidden_desc" } else { "lyrics.empty_desc" })
    }

    /// Les lignes affichées : mot à mot, sinon ligne à ligne.
    pub fn lyrics_lines(&self) -> &[crate::models::player::LyricLine] {
        if self.lyrics_words() { &self.views.lyrics.words } else { &self.views.lyrics.lines }
    }

    /// Position de lecture (ms).
    pub fn lyrics_ms(&self) -> f64 {
        self.data.player.position * 1000.
    }

    /// La dernière ligne commencée.
    pub fn lyrics_active(&self) -> Option<usize> {
        let ms = self.lyrics_ms();
        let n = self.lyrics_lines().iter().take_while(|l| l.at <= ms).count();
        n.checked_sub(1)
    }

    /// Des paroles mot à mot sont à l'écran : l'horloge doit battre vite.
    pub fn lyrics_fast(&self) -> bool {
        (self.menu == Some(crate::models::app::Menu::Lyrics) || self.views.mini.lyrics_open()) && self.lyrics_words()
    }
}

#[cfg(test)]
mod tests;
