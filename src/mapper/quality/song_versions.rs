//! Un album présent en plusieurs qualités : ses titres réunis, et le fichier à lire.

use crate::mapper::quality::version_labels;
use crate::models::quality::*;
use crate::query::album::album_list_row::AlbumListRow;
use crate::query::track::track_list_row::TrackListRow;
use crate::query::track::version_row::VersionRow;
use crate::service::library::album_folder::SPLIT_MARKER;
use std::collections::HashMap;

#[cfg(test)]
mod tests;

/// Écart de durée (s) accepté : titres de même nom, puis fichiers à la même place.
const SAME_TITLE_GAP: f64 = 4.;
const SAME_SLOT_GAP: f64 = 1.;
/// Même nom et même place, mais trop long : une autre version du titre.
const OTHER_TAKE_GAP: f64 = 30.;

/// Un fichier à rapprocher des autres.
struct Candidate<'a> {
    row: &'a VersionRow,
    sound: Option<Sound>,
    title: String,
    folder: &'a str,
}

/// Le titre sans casse, accents, ponctuation ni numéro en tête (« 03 - », « A1. »).
pub(crate) fn title_key(title: &str) -> String {
    let title = title.trim();
    let side = usize::from(title.starts_with(['A', 'B', 'C', 'D']));
    let digits = title[side..].bytes().take_while(u8::is_ascii_digit).count();
    let mut rest = title;
    if (1..=2).contains(&digits) {
        let after = title[side + digits..].trim_start();
        if let Some(name) = after.strip_prefix(['.', ')', '-', '_']).filter(|n| !n.trim().is_empty()) {
            rest = name;
        }
    }
    crate::helper::string::string::fold_latin(rest).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// À quel point deux fichiers sont le même titre : (pas la même place, écart de durée).
fn closeness(a: &Candidate, b: &Candidate) -> Option<(bool, f64)> {
    let slot = a.row.track_number.is_some() && a.row.track_number == b.row.track_number && a.row.disc_number == b.row.disc_number;
    let gap = if a.row.duration > 0. && b.row.duration > 0. { (a.row.duration - b.row.duration).abs() } else { f64::INFINITY };
    let named = !a.title.is_empty() && a.title == b.title;
    let same = (named && slot && (gap <= OTHER_TAKE_GAP || gap.is_infinite()))
        || (named && gap <= SAME_TITLE_GAP)
        || (slot && gap <= SAME_SLOT_GAP && a.folder != b.folder);
    same.then_some((!slot, gap))
}

fn order(c: &Candidate) -> (i64, i64, i64, i64) {
    c.sound.as_ref().map_or((0, 0, 0, 0), Sound::order)
}

/// Les fichiers groupés par titre ; deux fichiers du même son restent deux titres.
fn pair<'a, 'b>(files: &[&'b Candidate<'a>]) -> Vec<Vec<&'b Candidate<'a>>> {
    let mut files = files.to_vec();
    files.sort_by(|a, b| order(b).cmp(&order(a)));
    let mut songs: Vec<Vec<&Candidate>> = Vec::new();
    for file in files {
        let best = file.sound.as_ref().and_then(|sound| {
            let free = |s: &Vec<&Candidate>| s.iter().all(|f| f.sound.as_ref().is_some_and(|x| x.key() != sound.key()));
            songs
                .iter()
                .enumerate()
                .filter(|(_, s)| free(s))
                .filter_map(|(i, s)| Some((i, closeness(s[0], file)?)))
                .min_by(|(_, x), (_, y)| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)))
                .map(|(i, _)| i)
        });
        match best {
            Some(i) => songs[i].push(file),
            None => songs.push(vec![file]),
        }
    }
    songs
}

/// Les qualités de ces titres, la meilleure d'abord, quand l'album entier existe en double.
fn offers(songs: &[Vec<&Candidate>]) -> Vec<AlbumOffer> {
    let paired: Vec<_> = songs.iter().filter(|s| s.len() > 1).collect();
    if paired.len() * 2 < songs.len() {
        return Vec::new();
    }
    let mut list: Vec<(AlbumOffer, usize, i64)> = Vec::new();
    for (song, file) in songs.iter().flat_map(|s| s.iter().map(move |f| (s, f))) {
        let Some(sound) = &file.sound else { continue };
        let paired = usize::from(song.len() > 1);
        match list.iter_mut().find(|(o, ..)| o.sound.key() == sound.key()) {
            Some((o, n, kbps)) => {
                o.tracks += 1;
                o.size += file.row.size;
                *n += paired;
                *kbps += sound.kbps;
            }
            None => list.push((AlbumOffer { sound: sound.clone(), tracks: 1, size: file.row.size }, paired, sound.kbps)),
        }
    }
    list.retain(|(_, n, _)| n * 2 >= paired.len());
    let mut offers: Vec<AlbumOffer> = list
        .into_iter()
        .map(|(mut o, _, kbps)| {
            o.sound.kbps = kbps / o.tracks;
            o
        })
        .collect();
    offers.sort_by(|a, b| b.sound.order().cmp(&a.sound.order()));
    if offers.len() > 1 { offers } else { Vec::new() }
}

/// Les fiches à réunir : la principale d'abord, puis celles dont la moitié des titres y sont.
fn same_album<'a, 'b>(cards: &[(&'a str, Vec<&'b Candidate<'a>>)]) -> Vec<usize> {
    let rank = |i: usize| {
        // Le son le plus courant de la fiche.
        let files = &cards[i].1;
        let top = files.iter().map(|f| (files.iter().filter(|x| order(x).0 == order(f).0 && order(x).2 == order(f).2).count(), order(f))).max();
        (top.map(|t| t.1), files.len())
    };
    let Some(main) = (0..cards.len()).max_by(|a, b| rank(*a).cmp(&rank(*b)).then(cards[*b].0.cmp(cards[*a].0))) else { return Vec::new() };
    let mut kept = vec![main];
    for i in (0..cards.len()).filter(|i| *i != main) {
        let alone = pair(&cards[i].1).len();
        let both: Vec<&Candidate> = cards[main].1.iter().chain(&cards[i].1).copied().collect();
        let shared = pair(&both).iter().filter(|s| s.iter().any(|f| f.row.album_id == cards[main].0) && s.iter().any(|f| f.row.album_id == cards[i].0)).count();
        if shared > 0 && shared * 2 >= alone {
            kept.push(i);
        }
    }
    kept
}

impl VersionPolicy {
    /// Le meilleur rang parmi ces (son, poids), le meilleur son d'abord.
    fn choose(self, list: &[(&Sound, i64)]) -> usize {
        let lightest = || (0..list.len()).min_by_key(|i| list[*i].1).unwrap_or(0);
        match self {
            VersionPolicy::Best => 0,
            VersionPolicy::Cd => list.iter().position(|(s, _)| s.tier <= QualityTier::Cd).unwrap_or_else(lightest),
            VersionPolicy::Light => lightest(),
        }
    }
}

impl AlbumGroup {
    /// La qualité lue pour l'album : la sienne, sinon la préférée.
    pub fn current(&self, policy: VersionPolicy) -> Option<&AlbumOffer> {
        let chosen = self.choice.as_ref().and_then(|c| self.offers.iter().find(|o| o.sound.key() == *c));
        chosen.or_else(|| {
            // Par titre : un album plus complet dans une qualité n'y paraît pas plus lourd.
            let list: Vec<(&Sound, i64)> = self.offers.iter().map(|o| (&o.sound, o.size / o.tracks.max(1))).collect();
            self.offers.get(policy.choose(&list))
        })
    }
}

impl AlbumVersions {
    pub fn build(rows: &[VersionRow], policy: VersionPolicy) -> Self {
        let mut families: HashMap<(&str, &str, &str), Vec<Candidate>> = HashMap::new();
        for row in rows {
            // Un album séparé à la main ne se mélange plus aux autres.
            let split = if row.album_dir.contains(SPLIT_MARKER) { row.album_id.as_str() } else { "" };
            let path = crate::core::cue::virtual_path::real_path(&row.path);
            families.entry((&row.title_normalized, &row.artist_id, split)).or_default().push(Candidate {
                row,
                sound: Sound::of(&row.audio_format, row.bits_per_sample, row.sample_rate, row.bitrate),
                title: title_key(&row.title),
                folder: path.rfind(['\\', '/']).map_or("", |i| &path[..i]),
            });
        }
        let mut versions = Self { policy, ..Default::default() };
        for files in families.values() {
            let mut cards: Vec<(&str, Vec<&Candidate>)> = Vec::new();
            for f in files {
                match cards.iter_mut().find(|(id, _)| *id == f.row.album_id) {
                    Some((_, l)) => l.push(f),
                    None => cards.push((&f.row.album_id, vec![f])),
                }
            }
            let kept = same_album(&cards);
            for (_, (id, files)) in cards.iter().enumerate().filter(|(i, _)| !kept.contains(i)) {
                versions.add(vec![(*id).to_string()], files);
            }
            let union: Vec<&Candidate> = kept.iter().flat_map(|i| cards[*i].1.iter().copied()).collect();
            versions.add(kept.iter().map(|i| cards[*i].0.to_string()).collect(), &union);
        }
        versions
    }

    fn add(&mut self, cards: Vec<String>, files: &[&Candidate]) {
        let songs = pair(files);
        if songs.iter().all(|s| s.len() < 2) {
            return;
        }
        let album = self.albums.len();
        let choice = cards.iter().find_map(|c| files.iter().find(|f| f.row.album_id == *c).and_then(|f| f.row.version_sound.clone()));
        self.albums.push(AlbumGroup {
            main: cards[0].clone(),
            songs: songs.len() as i64,
            duration: songs.iter().map(|s| s[0].row.duration).sum(),
            offers: offers(&songs),
            choice,
            cards: cards.clone(),
        });
        self.by_album.extend(cards.into_iter().map(|c| (c, album)));
        for song in songs.into_iter().filter(|s| s.len() > 1) {
            let files: Vec<VersionFile> = song
                .iter()
                .filter_map(|f| {
                    Some(VersionFile {
                        id: f.row.id.clone(),
                        path: f.row.path.clone(),
                        album: f.row.album_id.clone(),
                        sound: f.sound.clone()?,
                        duration: f.row.duration,
                        size: f.row.size,
                        picked: f.row.version_pick,
                    })
                })
                .collect();
            let index = self.songs.len();
            self.by_path.extend(files.iter().map(|f| (f.path.clone(), index)));
            self.songs.push(SongVersions { files, album });
        }
    }

    /// Le titre de ce fichier, s'il existe en plusieurs qualités.
    pub fn song(&self, path: &str) -> Option<&SongVersions> {
        self.songs.get(*self.by_path.get(path)?)
    }

    pub fn album(&self, id: &str) -> Option<&AlbumGroup> {
        self.albums.get(*self.by_album.get(id)?)
    }

    /// La fiche qui représente cet album.
    pub fn main_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.album(id).map_or(id, |g| g.main.as_str())
    }

    /// Cet album et les fiches réunies avec lui.
    pub fn cards_of(&self, id: &str) -> Vec<String> {
        self.album(id).map_or_else(|| vec![id.to_string()], |g| g.cards.clone())
    }

    /// Les chemins du même titre, celui-ci compris.
    pub fn paths_of(&self, path: &str) -> Vec<String> {
        self.song(path).map_or_else(|| vec![path.to_string()], |s| s.files.iter().map(|f| f.path.clone()).collect())
    }

    pub fn same_song(&self, a: &str, b: &str) -> bool {
        a == b || self.by_path.get(a).is_some_and(|i| self.by_path.get(b) == Some(i))
    }

    /// Le fichier à lire, parmi ceux que `present` garde.
    fn choose<'a>(&self, song: &'a SongVersions, present: impl Fn(&VersionFile) -> bool) -> Option<&'a VersionFile> {
        let files: Vec<&VersionFile> = song.files.iter().filter(|f| present(f)).collect();
        let wanted = self.albums[song.album].current(self.policy).map(|o| o.sound.key());
        files
            .iter()
            .find(|f| f.picked)
            .or_else(|| files.iter().find(|f| wanted.as_ref() == Some(&f.sound.key())))
            .or_else(|| files.get(self.policy.choose(&files.iter().map(|f| (&f.sound, f.size)).collect::<Vec<_>>())))
            .copied()
    }

    /// Le fichier lu pour ce titre.
    pub fn chosen(&self, path: &str) -> Option<&VersionFile> {
        self.song(path).and_then(|s| self.choose(s, |_| true))
    }

    /// Chaque titre une fois, dans la qualité à lire ; `forced` garde ce fichier-là.
    pub fn shown(&self, tracks: Vec<TrackListRow>, forced: Option<&str>) -> Vec<TrackListRow> {
        if self.songs.is_empty() {
            return tracks;
        }
        let mut present: HashMap<usize, Vec<&TrackListRow>> = HashMap::new();
        for x in &tracks {
            if let Some(i) = self.by_path.get(&x.path) {
                present.entry(*i).or_default().push(x);
            }
        }
        let mut kept: HashMap<String, Option<f64>> = HashMap::new();
        for (i, rows) in present {
            let song = &self.songs[i];
            let file = rows
                .iter()
                .map(|x| x.path.as_str())
                .find(|p| forced == Some(p))
                .or_else(|| self.choose(song, |f| rows.iter().any(|x| x.path == f.path)).map(|f| f.path.as_str()));
            if let Some(path) = file {
                kept.insert(path.to_string(), rows.iter().find_map(|x| x.rating));
            }
        }
        tracks
            .into_iter()
            .filter(|x| !self.by_path.contains_key(&x.path) || kept.contains_key(&x.path))
            .map(|mut x| {
                // La note vaut pour toutes les qualités du titre.
                x.rating = x.rating.or_else(|| kept.get(&x.path).copied().flatten());
                if let Some(id) = &x.album_id {
                    x.album_id = Some(self.main_of(id).to_string());
                }
                x
            })
            .collect()
    }

    /// Une fiche par album, avec ses qualités.
    pub fn group_albums(&self, albums: Vec<AlbumListRow>) -> Vec<AlbumListRow> {
        if self.albums.is_empty() {
            return albums;
        }
        let mut hidden: HashMap<usize, Vec<AlbumListRow>> = HashMap::new();
        let mut list: Vec<AlbumListRow> = Vec::with_capacity(albums.len());
        let listed: std::collections::HashSet<String> = albums.iter().map(|a| a.id.clone()).collect();
        for a in albums {
            match self.by_album.get(&a.id).copied() {
                Some(g) if self.albums[g].main != a.id && listed.contains(&self.albums[g].main) => hidden.entry(g).or_default().push(a),
                _ => list.push(a),
            }
        }
        for a in &mut list {
            let Some(g) = self.by_album.get(&a.id).copied() else { continue };
            let group = &self.albums[g];
            if group.main != a.id {
                continue;
            }
            a.total_tracks = group.songs;
            a.total_duration = group.duration;
            a.versions = version_labels::badges(&group.offers);
            for other in hidden.remove(&g).unwrap_or_default() {
                a.max_bits = a.max_bits.max(other.max_bits);
                a.max_sample_rate = a.max_sample_rate.max(other.max_sample_rate);
                a.created_at = a.created_at.max(other.created_at);
                a.year = a.year.or(other.year);
                a.genre = a.genre.take().or(other.genre);
                a.cover_url = a.cover_url.take().or(other.cover_url);
                a.qualities.merge(other.qualities);
            }
        }
        list
    }
}
