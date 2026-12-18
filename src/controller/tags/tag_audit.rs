//! Le bilan « À corriger » du volet de l'atelier.

use std::collections::HashSet;
use crate::app::music_app::MusicApp;
use crate::commands::library::audit_command;

impl MusicApp {
    /// Passe la bibliothèque ouverte en revue ; l'ancien compte rendu reste affiché d'ici là.
    pub(crate) fn tags_audit_run(&mut self) {
        let Some(library) = self.data.library_id else { return };
        if self.library_remote() {
            return;
        }
        let a = &mut self.views.tag_audit;
        if a.library_id != Some(library) {
            a.report = None;
            a.concerned = 0;
        }
        a.library_id = Some(library);
        a.loading = true;
        a.error = None;
        a.seq += 1;
        let seq = a.seq;
        let app = self.backend.app.clone();
        self.backend.call(
            async move { audit_command::audit_library(app.state(), library).await },
            move |me, r| {
                let a = &mut me.views.tag_audit;
                if a.seq != seq {
                    return false;
                }
                a.loading = false;
                match r {
                    Ok(report) => {
                        a.concerned = report.groups.iter().flat_map(|g| g.paths.iter().map(String::as_str)).collect::<HashSet<_>>().len();
                        a.report = Some(report);
                    }
                    Err(e) => a.error = Some(e.full()),
                }
                true
            },
        );
    }
}
