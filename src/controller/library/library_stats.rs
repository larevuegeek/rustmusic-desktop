//! Statistiques de la bibliothèque : rechargées à l'ouverture de la page et après chaque
//! écoute comptée.

use crate::app::music_app::MusicApp;
use crate::commands::library::library_command;

impl MusicApp {
    /// Relit les statistiques ; les anciennes restent affichées jusqu'à la réponse.
    pub(crate) fn refresh_stats(&mut self) {
        let Some(id) = self.data.library_id else { return };
        let app = self.backend.app.clone();
        self.backend.call(
            async move { library_command::get_library_stats(app.state(), id).await },
            move |me, stats| {
                let Ok(stats) = stats else { return false };
                if me.data.library_id != Some(id) {
                    return false;
                }
                me.data.stats = Some(stats);
                true
            },
        );
    }
}
