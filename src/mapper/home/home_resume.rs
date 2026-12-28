//! La reprise de l'écoute : le morceau en cours ou le dernier écouté, son état, la suite.

use crate::models::home::*;
use crate::mapper::player::outputs::is_dsd;
use std::collections::HashSet;
use crate::models::app::Data;
use crate::helper::audio::bitrate;
use crate::helper::string::string::display_title;
use crate::helper::audio::khz;
use crate::helper::files::path::split_path;
use crate::helper::date::date_to_year;
use crate::helper::library::genre_split::split_genres;
use super::*;

/// Ce qui joue, sinon le dernier morceau écouté.
pub(crate) fn details(data: &Data) -> Option<Record> {
    if let (Some(path), Some(audio)) = (&data.player.path, &data.player.audio) {
        let tags = &audio.tags;
        let track = data.current_track().filter(|t| &t.path == path);
        let cover_path = track
            .and_then(|t| t.cover.clone())
            .or_else(|| data.recent.iter().find(|r| &r.path == path).and_then(|r| r.thumbnail_path.clone()));
        return Some(Record {
            path: path.clone(),
            title: display_title(tags.title.as_deref(), path, &karbon_ui::intl::t("common.unknown_title")),
            artist_name: readable_artists(tags.artist.as_deref()).unwrap_or_default(),
            album: tags.album.clone().unwrap_or_default(),
            year: tags.year.as_deref().map(date_to_year).unwrap_or_default(),
            genres: tags.genre.as_deref().map(split_genres).unwrap_or_default(),
            duration: if data.player.duration > 0. { data.player.duration } else { f64::from(audio.duration) },
            duration_label: String::new(),
            cover_path,
        })
        .map(with_duration_label);
    }
    // Changement de morceau : sa fiche audio se relit ; le morceau de la file en attendant,
    // pas le dernier de l'historique (autre titre, autre durée).
    if let Some(track) = data.player.path.as_ref().and_then(|p| data.current_track().filter(|t| &t.path == p)) {
        return Some(Record {
            path: track.path.clone(),
            title: display_title(Some(track.title.as_str()).filter(|t| !t.is_empty()), &track.path, &karbon_ui::intl::t("common.unknown_title")),
            artist_name: readable_artists(track.artist.as_deref()).unwrap_or_default(),
            duration: if data.player.duration > 0. { data.player.duration } else { track.duration.unwrap_or(0.) },
            cover_path: track.cover.clone(),
            ..Default::default()
        })
        .map(with_duration_label);
    }
    if data.player.closed {
        return None;
    }
    let last = data.recent.first()?;
    Some(Record {
        path: last.path.clone(),
        title: display_title(last.title.as_deref(), &last.path, &karbon_ui::intl::t("common.unknown_title")),
        artist_name: readable_artists(last.artist.as_deref()).unwrap_or_default(),
        album: last.album.clone().unwrap_or_default(),
        year: last.year.as_deref().map(date_to_year).unwrap_or_default(),
        genres: last.genre.as_deref().map(split_genres).unwrap_or_default(),
        duration: last.duration.unwrap_or(0.),
        duration_label: String::new(),
        cover_path: last.thumbnail_path.clone(),
    })
    .map(with_duration_label)
}

/// Durée affichée par le hero, d'après `duration`.
fn with_duration_label(mut record: Record) -> Record {
    record.duration_label = karbon_ui::intl::clock_padded(record.duration);
    record
}

/// La ligne d'état.
pub(crate) fn statut(data: &Data) -> Statut {
    let Some(audio) = &data.player.audio else {
        return Statut::default();
    };
    let dsd = is_dsd(&audio.audio_format);
    let format = if dsd {
        crate::helper::audio::dsd_label(audio.sample_rate)
    } else {
        format!("{:?}", audio.audio_format).to_uppercase()
    };
    let frequency = if audio.sample_rate == 0 {
        None
    } else if dsd {
        Some(format!("{:.1} MHz", audio.sample_rate as f64 / 1_000_000.).replace('.', ","))
    } else {
        Some(khz(audio.sample_rate))
    };
    let bits = (audio.bits_per_sample > 0 && !dsd).then(|| format!("{} bit", audio.bits_per_sample));
    let quality = [bits, frequency].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let chain = data.player.pipeline.as_ref();
    // Converti pour un lecteur réseau : « → WAV ».
    let converted = chain.and_then(|p| p.get("converted_to")?.as_str()?.split(' ').next()).map(|f| format!("→ {f}"));
    let output = chain
        .and_then(|p| p.get("output_sample_rate").or_else(|| p.get("output_rate")))
        .and_then(|v| v.as_u64())
        .filter(|rate| *rate as u32 != audio.sample_rate && *rate > 0)
        .map(|rate| format!("→ {}", khz(rate as u32)));
    let output = [converted, output].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let rate = if audio.bitrate > 0 { bitrate(audio.bitrate) } else { String::new() };
    let size = if audio.file_size > 0 { karbon_ui::intl::bytes(audio.file_size as u64) } else { String::new() };
    let bitrate = [&rate, &size].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
    let (folder, file) = split_path(&audio.path);
    Statut {
        format,
        quality,
        output,
        bitrate,
        rate,
        size,
        folder,
        file,
    }
}

pub(crate) const UP_NEXT_TOTAL: usize = 4;

/// La file, puis les derniers écoutés, puis du hasard, chacun sous son titre :
/// la file épuisée, rien n'est présenté comme « Ensuite » (#119).
pub(crate) fn up_next(data: &Data, details: &Record) -> Vec<CardGroup> {
    let queue: Vec<Card> = data
        .upcoming()
        .filter(|(_, t)| !t.title.trim().is_empty() && t.title != "Inconnu")
        .take(UP_NEXT_TOTAL)
        .map(|(index, t)| Card {
            key: format!("f:{}", t.queue_id),
            title: t.title.clone(),
            artist_name: readable_artists(t.artist.as_deref()).unwrap_or_default(),
            duration: t.duration.unwrap_or(0.),
            duration_label: karbon_ui::intl::clock_padded(t.duration.unwrap_or(0.)),
            cover_path: t.cover.clone(),
            launch: Launch::Queue(index),
        })
        .collect();
    let mut seen: HashSet<&str> = HashSet::new();
    seen.insert(details.path.as_str());
    for (_, t) in data.upcoming().take(UP_NEXT_TOTAL) {
        seen.insert(t.path.as_str());
    }
    let mut left = UP_NEXT_TOTAL - queue.len();
    let mut recent = Vec::new();
    for r in data.recent.iter() {
        if recent.len() >= left {
            break;
        }
        if !seen.insert(r.path.as_str()) {
            continue;
        }
        recent.push(Card {
            key: format!("r:{}", r.path),
            title: display_title(r.title.as_deref(), &r.path, &karbon_ui::intl::t("common.unknown_title")),
            artist_name: readable_artists(r.artist.as_deref()).unwrap_or_default(),
            duration: r.duration.unwrap_or(0.),
            duration_label: karbon_ui::intl::clock_padded(r.duration.unwrap_or(0.)),
            cover_path: r.thumbnail_path.clone(),
            launch: Launch::Recent(r.path.clone()),
        });
    }
    left -= recent.len();
    let mut random = Vec::new();
    for t in data.random.iter() {
        if random.len() >= left {
            break;
        }
        if !seen.insert(t.path.as_str()) {
            continue;
        }
        random.push(Card {
            key: format!("h:{}", t.path),
            title: t.title.clone(),
            artist_name: readable_artists(t.artist.as_deref()).unwrap_or_default(),
            duration: t.duration.unwrap_or(0.),
            duration_label: karbon_ui::intl::clock_padded(t.duration.unwrap_or(0.)),
            cover_path: t.thumbnail_path.clone(),
            launch: Launch::Random(t.path.clone()),
        });
    }
    let mut groups = Vec::new();
    let mut start = 0;
    for (key, label, cards) in [("queue", "home.up_next", queue), ("recent", "home.recently_played", recent), ("random", "home.random_pick", random)] {
        if cards.is_empty() {
            continue;
        }
        let len = cards.len();
        groups.push(CardGroup { key, label: karbon_ui::intl::t(label), start, cards });
        start += len;
    }
    groups
}
