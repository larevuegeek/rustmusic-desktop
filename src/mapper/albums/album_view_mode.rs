//! Le choix grille ou liste, commun aux pages de bibliothèque.

use crate::app::music_app::MusicApp;
use crate::models::albums::{AlbumsMsg, ViewMode};
use crate::models::app::{Choice, Msg};
use karbon_ui::intl::t;

impl MusicApp {
    /// Les deux boutons « Grille » et « Liste », l'actif marqué.
    pub(crate) fn view_choices(&self) -> Vec<Choice> {
        [(ViewMode::Grid, "albums_view.grid", "material-symbols:grid-view-outline-rounded"), (ViewMode::List, "albums_view.list", "material-symbols:view-list-outline-rounded")]
            .into_iter()
            .map(|(mode, l, i)| Choice { label: t(l), icon: i.into(), active: self.views.view_mode == mode, msg: Msg::Albums(AlbumsMsg::View(mode)), icon_only: true })
            .collect()
    }
}
