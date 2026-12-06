//! Écran de mise à jour du démarrage : ce qui se décide ou se fait avant d'afficher la
//! bibliothèque. Pour l'instant, la séparation des genres combinés (« Rap/Hip Hop »).

use crate::app::music_app::MusicApp;
use crate::commands::library::genre_command;
use crate::helper::library::genre_split::{clean_delimiters, delimiters};
use crate::models::maintenance::*;

impl MusicApp {
    /// Avant les données du profil : une question en attente passe d'abord.
    pub(crate) fn maintenance_check(&mut self) {
        // L'aperçu hors écran ne s'y arrête que pour le photographier (`--open boot`).
        if self.export && !self.export_boot {
            self.load_profile_data();
            return;
        }
        let app = self.backend.app.clone();
        let current = delimiters();
        self.backend.call(
            async move { genre_command::combined_genres_to_ask(app.state(), current).await },
            |me, found| {
                match found {
                    Ok(combined) if !combined.is_empty() => {
                        // Le point-virgule est coché d'office ; la barre oblique et la virgule se choisissent.
                        let chosen = clean_delimiters(&format!("{};", delimiters()));
                        me.maintenance = Some(MaintenanceState::GenreQuestion(GenreQuestion { combined, delimiters: chosen }));
                    }
                    Ok(_) => me.load_profile_data(),
                    Err(e) => {
                        log::error!("Genres combinés : {e}");
                        me.load_profile_data();
                    }
                }
                true
            },
        );
    }

    pub(crate) fn maintenance_update(&mut self, msg: MaintenanceMsg) -> bool {
        let Some(MaintenanceState::GenreQuestion(q)) = self.maintenance.as_mut() else { return false };
        let app = self.backend.app.clone();
        match msg {
            MaintenanceMsg::Delimiter(c) => {
                let mut chosen = q.delimiters.clone();
                if chosen.contains(c) {
                    chosen.retain(|x| x != c);
                } else {
                    chosen.push(c);
                }
                q.delimiters = clean_delimiters(&chosen);
            }
            MaintenanceMsg::Split => {
                let chosen = q.delimiters.clone();
                if chosen.is_empty() {
                    return false;
                }
                self.maintenance = Some(MaintenanceState::Working("genre_split.working"));
                self.backend.call(async move { genre_command::set_genre_delimiters(app.state(), chosen).await }, |me, r| {
                    if let Err(e) = r {
                        log::error!("Séparation des genres : {e}");
                    }
                    me.maintenance_done();
                    true
                });
            }
            MaintenanceMsg::Keep => {
                self.backend.call(async move { genre_command::keep_genres_whole(app.state()).await }, |me, r| {
                    if let Err(e) = r {
                        log::error!("Genres gardés entiers : {e}");
                    }
                    me.maintenance_done();
                    true
                });
            }
        }
        true
    }

    fn maintenance_done(&mut self) {
        self.maintenance = None;
        self.load_profile_data();
    }
}
