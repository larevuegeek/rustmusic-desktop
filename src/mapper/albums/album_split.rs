//! La fenêtre « Séparer l'album » et le bandeau de la page album (#108).

use karbon_ui::intl::{self, t, t_with};

use crate::app::music_app::MusicApp;
use crate::core::album_split::proposal::{propose, year_of, SplitProposal, SplitTags, SplitVerdict};
use crate::helper::string::string::{normalize_name, split_artists};
use crate::mapper::albums::album_detail::disc_order;
use crate::mapper::albums::split_columns;
use crate::models::albums::*;
use crate::query::track::track_list_row::TrackListRow;

/// Ce que les tags de ces morceaux proposent comme découpage.
pub(crate) fn proposal(tracks: &[TrackListRow]) -> SplitProposal {
    let tags: Vec<SplitTags> = tracks
        .iter()
        .map(|x| SplitTags { artist: x.artist.as_deref(), album_artist: x.album_artist.as_deref(), year: x.year.as_deref(), disc: x.disc_number, number: x.track_number })
        .collect();
    propose(&tags)
}

/// Ordre de la fenêtre : celui du disque, artiste par artiste quand chacun a plusieurs titres
/// (les titres à cocher ensemble se suivent).
pub(crate) fn window_order(mut tracks: Vec<TrackListRow>) -> Vec<TrackListRow> {
    tracks.sort_by(disc_order);
    let groups = proposal(&tracks).groups;
    if groups.iter().any(|g| g.len() < 2) {
        return tracks;
    }
    groups.into_iter().flatten().map(|i| tracks[i].clone()).collect()
}

/// L'artiste de ces morceaux (celui de l'album, sinon celui du titre) ; `None` s'ils diffèrent.
fn common_artist(tracks: &[&TrackListRow]) -> Option<String> {
    let name = |x: &TrackListRow| x.album_artist.as_deref().and_then(|a| split_artists(a).into_iter().next()).or_else(|| x.artist.clone()).unwrap_or_default();
    let first = name(tracks.first()?);
    (!first.is_empty() && tracks.iter().all(|x| normalize_name(&name(x)) == normalize_name(&first))).then_some(first)
}

/// « 1981 », « 1981-1984 », ou rien.
fn years(tracks: &[&TrackListRow]) -> Option<String> {
    let years: Vec<i32> = tracks.iter().filter_map(|x| year_of(x.year.as_deref())).collect();
    let (min, max) = (years.iter().min()?, years.iter().max()?);
    Some(if min == max { min.to_string() } else { format!("{min}-{max}") })
}

fn counted(n: usize, one: &str, many: &str) -> String {
    crate::helper::plural::count(n, one, many)
}

/// Le bandeau, seulement quand la proposition est sûre.
pub(crate) fn hint(tracks: &[TrackListRow]) -> Option<SplitHint> {
    let found = proposal(tracks);
    if !found.is_sure() {
        return None;
    }
    let names: Vec<String> = found
        .groups
        .iter()
        .map(|g| {
            let group: Vec<&TrackListRow> = g.iter().map(|i| &tracks[*i]).collect();
            let name = common_artist(&group).unwrap_or_else(|| t("album_split.several"));
            years(&group).map_or(name.clone(), |y| format!("{name} ({y})"))
        })
        .collect();
    let (last, before) = names.split_last()?;
    let list = format!("{} {} {last}", before.join(", "), t("smart.and"));
    let n = names.len();
    Some(SplitHint {
        title: if n == 2 { t("album_split.hint_two") } else { counted(n, "album_split.hint_n", "album_split.hint_n") },
        text: t_with("album_split.hint_text", &[("list", &list)]),
    })
}

impl AlbumSplit {
    fn note(&self) -> SplitNote {
        let plain = |title: &str, text: &str| SplitNote { kind: SplitNoteKind::Plain, title: t(title), text: t(text), by_artist: false, reset: false };
        if self.manual {
            return plain("album_split.manual_title", "album_split.manual_text");
        }
        if self.edited {
            return SplitNote { reset: true, ..plain("album_split.edited_title", "album_split.edited_text") };
        }
        if self.by_artist {
            return plain("album_split.by_artist_title", "album_split.by_artist_text");
        }
        if let SplitVerdict::Sure { doubled } = self.proposal.verdict {
            return SplitNote {
                kind: SplitNoteKind::Sure,
                title: t_with("album_split.sure_title", &[("n", &self.groups.len().to_string())]),
                ..plain("album_split.sure_title", if doubled { "album_split.sure_doubled" } else { "album_split.sure_text" })
            };
        }
        let text = match self.proposal.verdict {
            SplitVerdict::NoYear => "album_split.unsure_no_year",
            SplitVerdict::SameYear => "album_split.unsure_same_year",
            SplitVerdict::OneArtist => "album_split.unsure_one_artist",
            _ => "album_split.unsure_unclear",
        };
        SplitNote { kind: SplitNoteKind::Doubt, by_artist: self.proposal.verdict != SplitVerdict::OneArtist, ..plain("album_split.unsure_title", text) }
    }
}

impl MusicApp {
    pub fn album_split_view(&self) -> Option<SplitView> {
        let s = self.views.album_split.as_ref()?;
        let single = s.groups.len() == 1;
        let groups = s
            .groups
            .iter()
            .enumerate()
            .map(|(g, members)| {
                let tracks: Vec<&TrackListRow> = members.iter().map(|i| &s.tracks[*i]).collect();
                let artist = common_artist(&tracks);
                let rows: Vec<SplitRow> = members
                    .iter()
                    .map(|i| {
                        let x = &s.tracks[*i];
                        SplitRow {
                            i: *i,
                            number: x.track_number.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
                            title: x.title.clone(),
                            side: if artist.is_some() { x.duration.map(intl::clock).unwrap_or_default() } else { x.artist.clone().unwrap_or_default() },
                            on: s.selected.contains(i),
                        }
                    })
                    .collect();
                let cover = tracks.iter().find_map(|x| x.thumbnail_path.clone());
                SplitGroup {
                    i: g,
                    name: artist.unwrap_or_else(|| t("album_split.several")),
                    line: format!("{}, {}", years(&tracks).unwrap_or_else(|| t("album_split.no_year")), counted(members.len(), "album_split.tracks_one", "album_split.tracks_n")),
                    tint: cover.as_deref().and_then(|c| self.assets.as_ref()?.covers.get(c)).map(|img| img.dominant_hue()).unwrap_or((150., 0.)),
                    cover,
                    all: members.iter().all(|i| s.selected.contains(i)),
                    target: !single && !s.selected.iter().all(|i| members.contains(i)),
                    columns: split_columns(rows, if single { 2 } else { 1 }),
                }
            })
            .collect();
        Some(SplitView {
            title: t_with("album_split.title", &[("title", &s.title)]),
            // « un seul titre » : 1 seulement, pas le « one » russe de 21.
            subtitle: if s.tracks.len() == 1 { t("album_split.subtitle_one") } else { counted(s.tracks.len(), "album_split.subtitle_n", "album_split.subtitle_n") },
            manual: s.manual,
            note: s.note(),
            groups,
            selected: (!s.selected.is_empty()).then(|| counted(s.selected.len(), "album_split.selected_one", "album_split.selected_n")),
            confirm: if single { t("album_split.confirm_none") } else { t_with("album_split.confirm", &[("n", &s.groups.len().to_string())]) },
            ready: !single,
            applying: s.applying,
        })
    }

    /// Les pochettes de la fenêtre, pour leur teinte et leur vignette.
    pub(crate) fn album_split_covers(&self) -> impl Iterator<Item = String> + '_ {
        self.album_split_view().into_iter().flat_map(|v| v.groups).filter_map(|g| g.cover)
    }
}
