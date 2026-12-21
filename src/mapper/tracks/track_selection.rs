use crate::app::music_app::MusicApp;
use crate::models::app::Msg;
use crate::models::library::CollectionSource;
use crate::models::tracks::SelectionMsg;
use crate::query::track::track_list_row::TrackListRow;
use crate::entity::playlist::playlist::Playlist;

impl crate::models::tracks::Selection {
    /// « 3 titres sélectionnés ».
    pub fn count_label(&self) -> String {
        crate::controller::tracks::track_selection::count_label(self.picked.len() + self.sets.len(), "actions.selected_one", "actions.selected_n")
    }
}

impl MusicApp {
    /// La sélection en cours, dès qu'un titre est coché.
    pub fn active_selection(&self) -> Option<&crate::models::tracks::Selection> {
        self.views.selection.as_ref().filter(|s| !s.picked.is_empty() || !s.sets.is_empty())
    }

    /// En sélection, le clic d'une carte la coche au lieu de l'ouvrir : (clic, coche). Une
    /// carte sans `source` (Titres aimés, « Sans genre ») reste inerte le temps de la sélection.
    pub(crate) fn pickable(&self, source: Option<CollectionSource>, open: Msg) -> (Msg, Option<bool>) {
        match (&self.views.selection, source) {
            (None, _) => (open, None),
            (Some(s), Some(source)) => {
                let on = s.sets.contains(&source);
                (Msg::Selection(SelectionMsg::Pick(source)), Some(on))
            }
            (Some(_), None) => (Msg::Noop, None),
        }
    }

    /// Le morceau de rang `i` est coché.
    pub fn selected(&self, i: usize) -> bool {
        self.views.selection.as_ref().is_some_and(|s| s.picked.contains_key(&i))
    }

    /// Toute la liste est cochée.
    pub fn all_selected(&self) -> bool {
        self.views.selection.as_ref().is_some_and(|s| s.all)
    }

    pub fn selecting(&self) -> bool {
        self.views.selection.is_some()
    }

    pub(crate) fn selection_tracks(&self) -> Vec<TrackListRow> {
        self.views.selection.as_ref().map(|s| s.picked.values().cloned().collect()).unwrap_or_default()
    }

    /// Les playlists où verser la sélection, celles de la source de ses morceaux : (id, nom, icône, couleur, nombre).
    pub fn selection_playlists(&self) -> Vec<(i64, String, String, String, i64)> {
        let Some(s) = self.views.selection.as_ref() else { return Vec::new() };
        let library = self.data.library().map_or(0, |l| l.server_id.unwrap_or(0));
        let sources = selection_source_ids(s.picked.values().map(|t| t.path.as_str()), !s.sets.is_empty(), library);
        playlists_for_sources(&self.data.playlists, &sources).into_iter().map(|p| (p.id, p.name.clone(), p.icon.clone(), p.color.clone(), p.track_count)).collect()
    }
}

/// Source d'un morceau : 0 pour cet ordinateur, sinon le serveur de son chemin `remote://`.
pub(crate) fn track_source(path: &str) -> Option<i64> {
    use crate::service::external_server::track_service::{is_remote, parse};
    if is_remote(path) { parse(path).map(|(server, _)| server) } else { Some(0) }
}

/// Sources des morceaux cochés ; cartes cochées (lues au moment d'agir) ou rien encore :
/// celle de la bibliothèque ouverte.
pub(crate) fn selection_source_ids<'a>(paths: impl Iterator<Item = &'a str>, sets: bool, library: i64) -> Vec<i64> {
    let mut ids: Vec<i64> = paths.filter_map(track_source).collect();
    if sets || ids.is_empty() {
        ids.push(library);
    }
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Les playlists (hors automatiques) qui prennent les morceaux de ces sources.
pub(crate) fn playlists_for_sources<'a>(playlists: &'a [Playlist], sources: &[i64]) -> Vec<&'a Playlist> {
    playlists.iter().filter(|p| !p.is_smart && sources.contains(&p.source_id)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playlist(id: i64, source_id: i64, server_id: Option<i64>, is_smart: bool) -> Playlist {
        Playlist { id, source_id, server_id, is_smart, ..Default::default() }
    }

    fn ids(list: Vec<&Playlist>) -> Vec<i64> {
        list.iter().map(|p| p.id).collect()
    }

    #[test]
    fn the_playlists_offered_are_those_of_the_tracks_source() {
        let all = [playlist(1, 0, None, false), playlist(2, 0, None, true), playlist(3, 7, Some(7), false), playlist(4, 7, None, false), playlist(5, 9, Some(9), false)];
        // Morceaux du serveur 7 : ses playlists, synchronisées ou non, jamais celles d'un autre serveur.
        let remote = selection_source_ids(["remote://7/al/s1", "remote://7/al/s2"].into_iter(), false, 7);
        assert_eq!(remote, [7]);
        assert_eq!(ids(playlists_for_sources(&all, &remote)), [3, 4]);
        // Morceaux de l'ordinateur : les playlists locales, sans les automatiques.
        let local = selection_source_ids([r"C:\Musique\a.flac"].into_iter(), false, 0);
        assert_eq!(ids(playlists_for_sources(&all, &local)), [1]);
        // Les deux mêlés : chacun peut aller dans les playlists de sa source.
        let mixed = selection_source_ids([r"C:\Musique\a.flac", "remote://9/al/s1"].into_iter(), false, 0);
        assert_eq!(ids(playlists_for_sources(&all, &mixed)), [1, 5]);
    }

    #[test]
    fn cards_or_nothing_yet_fall_back_to_the_library_source() {
        assert_eq!(selection_source_ids(std::iter::empty(), false, 7), [7]);
        assert_eq!(selection_source_ids(std::iter::empty(), true, 0), [0]);
        // Un album coché en plus de morceaux : leur source et celle de la bibliothèque.
        assert_eq!(selection_source_ids(["remote://9/al/s1"].into_iter(), true, 7), [7, 9]);
        // Chemin distant illisible : ignoré.
        assert_eq!(selection_source_ids(["remote://x/"].into_iter(), false, 0), [0]);
    }
}
