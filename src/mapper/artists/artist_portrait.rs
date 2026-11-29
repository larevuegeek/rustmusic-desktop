//! Affichage de la fenêtre du portrait.

use crate::models::artists::*;
use karbon_ui::intl;
use karbon_ui::intl::t;
use crate::models::app::{Choice, Msg};

impl PortraitSource {
    pub fn name(self) -> String {
        match self {
            PortraitSource::All => t("portrait.source_all"),
            PortraitSource::Deezer => "Deezer".into(),
            PortraitSource::Wikipedia => "Wikipédia".into(),
        }
    }
}

impl PortraitHit {
    /// « 1 234 fans » (Deezer), la description de l'article (Wikipédia).
    pub fn detail_label(&self) -> String {
        match self.source {
            PortraitSource::Deezer => {
                let n = self.detail.as_deref().and_then(|d| d.parse::<i64>().ok()).unwrap_or(0);
                t("portrait.fans").replace("{n}", &intl::number(n))
            }
            _ => self.detail.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| PortraitSource::Wikipedia.name()),
        }
    }

    pub fn source_icon(&self) -> &'static str {
        match self.source {
            PortraitSource::Deezer => "material-symbols:group-outline-rounded",
            _ => "simple-icons:wikipedia",
        }
    }
}

impl PortraitEditor {
    fn count(&self, source: PortraitSource) -> usize {
        if source == PortraitSource::All { self.hits.len() } else { self.hits.iter().filter(|h| h.source == source).count() }
    }

    /// Les portraits du filtre choisi, avec leur rang dans `hits`.
    pub fn shown(&self) -> Vec<(usize, &PortraitHit)> {
        self.hits.iter().enumerate().filter(|(_, h)| self.source == PortraitSource::All || h.source == self.source).collect()
    }

    pub fn sources(&self) -> Vec<Choice> {
        [PortraitSource::All, PortraitSource::Deezer, PortraitSource::Wikipedia]
            .into_iter()
            .map(|s| Choice {
                label: format!("{} · {}", s.name(), self.count(s)),
                icon: String::new(),
                active: self.source == s,
                msg: Msg::Portrait(PortraitMsg::Source(s)),
                icon_only: false,
            })
            .collect()
    }

    pub fn selected_hit(&self) -> Option<&PortraitHit> {
        self.selected.and_then(|i| self.hits.get(i))
    }

    /// L'image du grand rond : l'aperçu du portrait choisi, sinon l'actuel.
    pub fn preview(&self) -> Option<String> {
        match self.selected_hit() {
            Some(h) => h.thumb.clone(),
            None => self.current.clone(),
        }
    }

    pub fn preview_title(&self) -> &str {
        self.selected_hit().map_or(self.name.as_str(), |h| h.title.as_str())
    }

    /// Sous le nom : la source de l'aperçu, ou « Aucun portrait ».
    pub fn preview_note(&self) -> String {
        match self.selected_hit() {
            Some(h) => h.source.name(),
            None if self.current.is_none() => t("portrait.none"),
            None => String::new(),
        }
    }
}
