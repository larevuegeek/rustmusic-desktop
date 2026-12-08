//! L'inventaire « À corriger » : l'écran de l'atelier ouvert sans fichier.

use std::collections::HashSet;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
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

    /// Verse une catégorie dans l'atelier ; en sortir ramène à l'inventaire.
    pub(crate) fn tags_audit_pick(&mut self, index: usize) -> bool {
        let Some(g) = self.views.tag_audit.report.as_ref().and_then(|r| r.groups.get(index)) else { return false };
        self.views.workshop_paths = Some(g.paths.clone());
        self.views.workshop_source = Some(t(&format!("audit.kind.{}", g.kind)));
        self.tags_open(None);
        if let Some(p) = self.views.tags.as_mut() {
            p.from_audit = true;
        }
        true
    }
}
