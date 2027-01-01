//! Menu « Ajouter à une playlist » du lecteur : les dernières utilisées en tête, puis les autres ;
//! un champ de recherche dès qu'il y en a beaucoup.

use crate::app::music_app::MusicApp;
use crate::entity::playlist::playlist::Playlist;
use crate::helper::string::string::find_folded;
use crate::models::player::{PlayerAddGroup, PlayerAddMenu, PlayerAddRow};
use karbon_ui::intl::{t, t_count};

/// Nombre de playlists à partir duquel la recherche et les groupes apparaissent.
const SEARCH_FROM: usize = 8;
const RECENT: usize = 3;
/// Hauteur de la liste : huit lignes, moins dans une petite fenêtre (le reste du menu et le
/// lecteur prennent 270 px).
const LIST_HEIGHT: f32 = 384.;
const AROUND_LIST: f32 = 270.;

/// Les dernières playlists modifiées (un ajout compte), puis les autres dans l'ordre reçu.
pub(crate) fn recent_first<'a>(playlists: &[&'a Playlist]) -> (Vec<&'a Playlist>, Vec<&'a Playlist>) {
    let mut recent = playlists.to_vec();
    recent.sort_by(|a, b| used_at(b).cmp(used_at(a)));
    recent.truncate(RECENT);
    let others = playlists.iter().copied().filter(|p| !recent.iter().any(|r| r.id == p.id)).collect();
    (recent, others)
}

fn used_at(p: &Playlist) -> &str {
    p.updated_at.as_deref().unwrap_or(&p.created_at)
}

impl MusicApp {
    pub(crate) fn player_add_menu(&self) -> PlayerAddMenu {
        let playlists = self.track_menu_playlists();
        let (query, cursor) = self.views.track_menu.as_ref().map_or(("", None), |m| (m.playlist_query.trim(), m.playlist_cursor));
        let search = playlists.len() >= SEARCH_FROM;
        let searching = search && !query.is_empty();
        let groups = if searching {
            vec![(None, playlists.into_iter().filter(|p| find_folded(&p.name, query).is_some()).collect())]
        } else if search {
            let (recent, others) = recent_first(&playlists);
            vec![(Some(t("menu.playlists_recent")), recent), (Some(t("menu.playlists_other")), others)]
        } else {
            vec![(None, playlists)]
        };
        let mut rank = 0;
        let groups = groups
            .into_iter()
            .map(|(title, list): (Option<String>, Vec<&Playlist>)| PlayerAddGroup {
                title,
                rows: list
                    .into_iter()
                    .map(|p| {
                        let active = cursor == Some(rank);
                        rank += 1;
                        self.player_add_row(p, query, active)
                    })
                    .collect(),
            })
            .collect();
        PlayerAddMenu { search, searching, groups, room: (self.viewport.get().1 - AROUND_LIST).clamp(132., LIST_HEIGHT) }
    }

    fn player_add_row(&self, p: &Playlist, query: &str, active: bool) -> PlayerAddRow {
        let hit = find_folded(&p.name, query).unwrap_or(p.name.len()..p.name.len());
        PlayerAddRow {
            id: p.id,
            name: [p.name[..hit.start].into(), p.name[hit.clone()].into(), p.name[hit.end..].into()],
            count: if p.track_count == 0 { t("sidebar.empty") } else { t_count(p.track_count, "home.track_one", "home.tracks_n") },
            color: p.color.clone(),
            icon: if p.icon.is_empty() { "lucide:list-music".into() } else { p.icon.clone() },
            covers: self.data.covers.get(&format!("playlist:{}", p.id)).cloned().unwrap_or_default(),
            active,
        }
    }
}
