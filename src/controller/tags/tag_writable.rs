//! Les formats dont on sait réécrire les tags : on ne propose ni n'envoie les autres.

use std::path::Path;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::core::audio_metadata::injector::injector;
use crate::models::layout::ToastKind;

impl MusicApp {
    /// Garde les fichiers réinscriptibles (lus hors de l'interface), puis continue ; un avis
    /// dit combien ont été écartés, ou qu'il n'en reste aucun.
    pub(crate) fn with_writable(&mut self, paths: Vec<String>, title: String, then: impl FnOnce(&mut MusicApp, Vec<String>) -> bool + Send + 'static) {
        self.backend.call(
            async move {
                let total = paths.len();
                let kept = tokio::task::spawn_blocking(move || paths.into_iter().filter(|p| injector::is_writable(Path::new(p))).collect::<Vec<_>>()).await.unwrap_or_default();
                (total, kept)
            },
            move |me, (total, kept)| {
                if kept.is_empty() {
                    me.toast(ToastKind::Info, title, Some(t("tags.none_writable")));
                    return true;
                }
                if kept.len() < total {
                    me.toast(ToastKind::Info, title.clone(), Some(format!("{} {}", total - kept.len(), crate::helper::plural::count(total - kept.len(), "tags.skipped_unsupported", "tags.skipped_unsupported"))));
                }
                then(me, kept)
            },
        );
    }

    /// Le fichier est-il réinscriptible ? Lu hors de l'interface ; `then` reçoit la réponse.
    pub(crate) fn check_writable(&mut self, path: String, then: impl FnOnce(&mut MusicApp, bool) -> bool + Send + 'static) {
        self.backend.call(
            async move { tokio::task::spawn_blocking(move || injector::is_writable(Path::new(&path))).await.unwrap_or(false) },
            then,
        );
    }
}
