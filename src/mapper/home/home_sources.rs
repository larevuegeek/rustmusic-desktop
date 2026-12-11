//! Les sources (cet ordinateur, serveurs) et les bibliothèques.

use crate::models::home::*;
use crate::models::app::Data;
use karbon_ui::intl::{t, t_count, t_with};

/// Cet ordinateur, chaque serveur, puis toutes les sources.
pub(crate) fn sources(data: &Data) -> Vec<Source> {
    let locales: Vec<_> = data.libraries.iter().filter(|l| l.server_id.is_none()).collect();
    let tracks_count: i64 = locales.iter().map(|l| l.total_tracks).sum();
    let mut sources = vec![Source {
        id: Some(0),
        name: karbon_ui::intl::t("sources.local"),
        icon: "material-symbols:computer-outline-rounded",
        tint: "local",
        detail: format!(
            "{} · {}",
            match locales.len() {
                1 => t("sources.library_one"),
                n => t_with("sources.libraries_n", &[("n", &n.to_string())]),
            },
            t_count(tracks_count, "home.track_one", "home.tracks_n")
        ),
        online: None,
    }];
    for s in &data.servers {
        let tracks_count: i64 = data
            .libraries
            .iter()
            .filter(|l| l.server_id == Some(s.server.id))
            .map(|l| l.total_tracks)
            .sum();
        sources.push(Source {
            id: Some(s.server.id),
            name: s.server.name.clone(),
            icon: "material-symbols:cloud-outline-rounded",
            tint: "serveur",
            detail: format!(
                "{} · {}",
                if data.server_online.get(&s.server.id).copied().unwrap_or(false) { t("sources.online") } else { t("sources.unreachable") },
                t_count(tracks_count, "home.track_one", "home.tracks_n")
            ),
            online: Some(data.server_online.get(&s.server.id).copied().unwrap_or(false)),
        });
    }
    if !data.servers.is_empty() {
        let total: i64 = data.libraries.iter().map(|l| l.total_tracks).sum();
        sources.push(Source {
            id: None,
            name: t("sources.all"),
            icon: "material-symbols:stacks-outline-rounded",
            tint: "toutes",
            detail: t_count(total, "home.track_one", "home.tracks_n"),
            online: None,
        });
    }
    sources
}

/// Vrai si la bibliothèque (`server_id`) appartient à la source : `None` toutes,
/// `Some(0)` cet ordinateur, sinon ce serveur.
pub(crate) fn in_source(server_id: Option<i64>, source: Option<i64>) -> bool {
    match source {
        None => true,
        Some(0) => server_id.is_none(),
        Some(id) => server_id == Some(id),
    }
}

pub(crate) fn libraries(data: &Data, source: Option<i64>) -> Vec<Library> {
    data.libraries
        .iter()
        .filter(|l| in_source(l.server_id, source))
        .map(|l| {
            let tracks_count = t_count(l.total_tracks, "home.track_one", "home.tracks_n");
            let albums = if l.total_albums == 1 {
                t("years_view.year_album")
            } else {
                t_with("years_view.year_albums", &[("n", &l.total_albums.to_string())])
            };
            Library {
                id: l.id,
                name: l.name.clone(),
                summary: format!("{tracks_count} · {albums}"),
                tracks_count,
                albums,
                default_value: l.is_default,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::in_source;

    #[test]
    fn a_source_only_holds_its_own_libraries() {
        // « Cet ordinateur » : les bibliothèques locales seulement.
        assert!(in_source(None, Some(0)));
        assert!(!in_source(Some(2), Some(0)));
        // Un serveur : les siennes, pas celles d'un autre ni les locales.
        assert!(in_source(Some(2), Some(2)));
        assert!(!in_source(Some(3), Some(2)));
        assert!(!in_source(None, Some(2)));
        // « Toutes les sources » les contient toutes.
        assert!(in_source(None, None));
        assert!(in_source(Some(2), None));
    }
}
