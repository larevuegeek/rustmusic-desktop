//! « Compléter ce morceau » : le morceau du lecteur sans tags, et les autres fichiers de
//! son dossier, complétés d'après leur chemin ou un album trouvé en ligne.

use crate::app::music_app::MusicApp;
use crate::commands::tags::metadata_command::{self, LocalTrackPayload};
use crate::commands::tags::tag_command;
use crate::controller::tags::{tag_values, SOURCE_KEY};
use crate::core::metadata_source::model::Source;
use crate::core::tag_guess::guess::{self, Origin};
use crate::helper::files::audio_formats::is_audio_extension;
use crate::mapper::tags::{fix_items, FIELDS};
use crate::models::layout::{Popin, PopinBody, PopinSize};
use crate::models::tags::*;
use karbon_ui::intl::t;
use karbon_ui::storage;

/// Au plus tant de voisins lus dans le dossier.
const MAX_SIBLINGS: usize = 200;

fn origin_key(o: Origin) -> &'static str {
    match o {
        Origin::File => "file",
        Origin::Folder => "folder",
        Origin::Parent => "parent",
    }
}

/// Le morceau d'abord, puis les fichiers audio de son dossier, par nom.
fn folder_files(path: &str) -> Vec<String> {
    let dir = std::path::Path::new(path).parent().map(|d| d.to_path_buf());
    let mut others: Vec<String> = dir
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()).is_some_and(is_audio_extension))
                .map(|p| p.to_string_lossy().to_string())
                .filter(|p| p != path)
                .collect()
        })
        .unwrap_or_default();
    others.sort_by_key(|p| p.to_lowercase());
    others.truncate(MAX_SIBLINGS);
    std::iter::once(path.to_string()).chain(others).collect()
}

impl MusicApp {
    pub(crate) fn fix_state(&mut self) -> Option<&mut FixState> {
        match self.views.popin.as_mut().map(|p| &mut p.body) {
            Some(PopinBody::Fix(s)) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn fix_update(&mut self, msg: FixMsg) -> bool {
        match msg {
            FixMsg::Open(path) => return self.fix_open(path),
            FixMsg::Search => return self.fix_search(),
            FixMsg::Pick(id) => return self.fix_pick(id),
            FixMsg::Write => return self.fix_write(),
            FixMsg::Workshop => return self.fix_workshop(),
            _ => {}
        }
        let Some(s) = self.fix_state() else { return false };
        match msg {
            FixMsg::Online(on) => {
                s.online = on;
                if on && !s.searched && !s.searching {
                    return self.fix_search();
                }
            }
            FixMsg::Value(i, v) => {
                if let (Some(value), Some(source)) = (s.values.get_mut(i), s.sources.get_mut(i)) {
                    *value = v;
                    *source = "typed";
                }
            }
            FixMsg::Siblings => s.siblings = !s.siblings,
            FixMsg::Auto => s.auto = true,
            FixMsg::ToggleFile(i) => {
                if let Some(f) = s.files.get_mut(i) {
                    f.on = !f.on;
                }
            }
            FixMsg::Source(mb) => {
                if s.musicbrainz == mb {
                    return false;
                }
                s.musicbrainz = mb;
                if let Err(e) = storage::local().set(SOURCE_KEY, if mb { "musicbrainz" } else { "deezer" }) {
                    log::warn!("Préférences locales : {e}");
                }
                return self.fix_search();
            }
            FixMsg::Query(v) => s.query = v,
            FixMsg::Unpick => {
                if let Some(before) = s.before.take() {
                    s.values = before.values;
                    s.sources = before.sources;
                    for (f, (title, track)) in s.files.iter_mut().zip(before.titles) {
                        f.title = title;
                        f.track = track;
                        f.artist = None;
                    }
                }
                s.picked = None;
                s.cover = None;
            }
            FixMsg::Open(_) | FixMsg::Search | FixMsg::Pick(_) | FixMsg::Write | FixMsg::Workshop => {}
        }
        true
    }

    fn fix_open(&mut self, path: String) -> bool {
        let musicbrainz = storage::local().get(SOURCE_KEY).as_deref() == Some("musicbrainz");
        let st = FixState { path: path.clone(), loading: true, siblings: true, musicbrainz, ..Default::default() };
        self.open_popin(Popin { title: t("fix.title"), icon: None, body: PopinBody::Fix(Box::new(st)), size: PopinSize::Xl, bare: true, flush: true });
        self.backend.call(
            async move {
                let paths = tokio::task::spawn_blocking(move || folder_files(&path)).await.unwrap_or_default();
                tag_command::read_workshop_tracks(paths).await.unwrap_or_default()
            },
            |me, read| {
                let roots: Vec<String> = me.data.library_dirs.iter().map(|d| d.path.clone()).collect();
                let roots: Vec<&str> = roots.iter().map(String::as_str).collect();
                let Some(s) = me.fix_state() else { return false };
                s.loading = false;
                s.files = read
                    .into_iter()
                    .map(|w| {
                        let tags = tag_values(&w.tags);
                        let h = guess::read(&w.path, &roots);
                        let pick = |f: usize| if tags[f].trim().is_empty() { h.best(FIELDS[f]).map(|x| x.value.clone()).unwrap_or_default() } else { tags[f].clone() };
                        FixFile { title: pick(1), track: pick(0), path: w.path, readable: w.readable && w.writable, has_cover: w.cover.is_some(), tags, on: true, artist: None }
                    })
                    .collect();
                let Some(first) = s.files.first() else { return true };
                let h = guess::read(&first.path, &roots);
                for (k, f) in FIX_FIELDS.iter().enumerate() {
                    let tag = first.tags[*f].trim();
                    (s.values[k], s.sources[k]) = if !tag.is_empty() {
                        (tag.to_string(), "tag")
                    } else if let Some(b) = h.best(FIELDS[*f]) {
                        (b.value.clone(), origin_key(b.origin))
                    } else {
                        (String::new(), "")
                    };
                }
                s.query = [&s.values[1], &s.values[2]].iter().filter(|v| !v.is_empty()).map(|v| v.as_str()).collect::<Vec<_>>().join(" ");
                true
            },
        );
        true
    }

    fn fix_search(&mut self) -> bool {
        let Some(s) = self.fix_state() else { return false };
        s.seq += 1;
        s.hits.clear();
        if s.query.trim().is_empty() {
            s.searching = false;
            return true;
        }
        s.searching = true;
        s.error = None;
        let (seq, source, query) = (s.seq, if s.musicbrainz { Source::Musicbrainz } else { Source::Deezer }, s.query.clone());
        self.backend.call(async move { metadata_command::metadata_search_albums(source, query, Some(8)).await }, move |me, r| {
            let Some(s) = me.fix_state() else { return false };
            if s.seq != seq {
                return false;
            }
            s.searching = false;
            s.searched = true;
            match r {
                Ok(found) => {
                    let covers: Vec<(String, String)> = found.iter().filter_map(|h| h.cover.clone().map(|c| (h.id.clone(), c))).collect();
                    s.hits = found;
                    if let Some(id) = s.hits.first().map(|h| h.id.clone()).filter(|_| s.auto) {
                        me.fix_pick(id);
                    }
                    for (id, url) in covers {
                        me.backend.call(async move { crate::service::radio::radio_service::logo(&url).await }, move |me, path| {
                            let Some(s) = me.fix_state() else { return false };
                            if let Some(p) = path {
                                s.thumbs.insert(id, p);
                            }
                            true
                        });
                    }
                }
                Err(e) => s.error = Some(e.full()),
            }
            true
        });
        true
    }

    /// L'album choisi : ses titres rapprochés des fichiers, par numéro et par nom.
    fn fix_pick(&mut self, id: String) -> bool {
        let Some(s) = self.fix_state() else { return false };
        if s.matching.is_some() {
            return false;
        }
        s.matching = Some(id.clone());
        s.error = None;
        let source = if s.musicbrainz { Source::Musicbrainz } else { Source::Deezer };
        let count = if s.siblings { s.files.len() } else { 1 };
        let tracks: Vec<LocalTrackPayload> = s
            .files
            .iter()
            .take(count)
            .enumerate()
            .map(|(index, f)| {
                let (title, track) = if index == 0 { (&s.values[0], &s.values[4]) } else { (&f.title, &f.track) };
                LocalTrackPayload { index, title: title.clone(), track_number: track.parse().ok(), duration: None }
            })
            .collect();
        self.backend.call(async move { metadata_command::metadata_match_album(source, id, tracks).await }, move |me, r| {
            let Some(s) = me.fix_state() else { return false };
            s.matching = None;
            let p = match r {
                Ok(p) => p,
                Err(e) => {
                    s.error = Some(e.full());
                    return true;
                }
            };
            if s.before.is_none() {
                let titles = s.files.iter().map(|f| (f.title.clone(), f.track.clone())).collect();
                s.before = Some(Box::new(FixBefore { values: s.values.clone(), sources: s.sources, titles }));
            }
            let album = p.album;
            let various = album.artist.to_lowercase().starts_with("various");
            let mut matched = 0;
            for m in &p.matches {
                let Some(track) = m.remote_key.and_then(|k| album.tracks.iter().find(|x| x.key == k)) else { continue };
                let Some(f) = s.files.get_mut(m.local_index) else { continue };
                matched += 1;
                f.title = track.title.clone();
                f.track = track.position.to_string();
                // Compilation : l'artiste de chaque titre.
                f.artist = (various || track.artist != album.artist).then(|| track.artist.clone()).filter(|a| !a.is_empty());
                if m.local_index == 0 {
                    s.values[0] = track.title.clone();
                    s.values[4] = track.position.to_string();
                    s.sources[0] = "online";
                    s.sources[4] = "online";
                }
            }
            let artist = s.files.first().and_then(|f| f.artist.clone()).unwrap_or_else(|| album.artist.clone());
            for (k, v) in [(1, Some(artist)), (2, Some(album.title.clone())), (3, album.year.clone())] {
                if let Some(v) = v.filter(|v| !v.is_empty()) {
                    s.values[k] = v;
                    s.sources[k] = "online";
                }
            }
            let source = if s.musicbrainz { "MusicBrainz" } else { "Deezer" };
            let meta = [Some(album.artist.clone()), album.year.clone()].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            s.picked = Some(FixPicked { title: album.title.clone(), meta, source: source.into(), titles: matched });
            s.online = false;
            s.cover = None;
            if let Some(url) = album.cover {
                me.backend.call(async move { tag_command::prepare_image_from_url(url).await }, |me, r| {
                    let Some(s) = me.fix_state() else { return false };
                    if let (Ok(img), true) = (r, s.picked.is_some()) {
                        s.cover = Some(RemoteCover { path: img.path, src: img.src, size: (img.width, img.height) });
                    }
                    true
                });
            }
            true
        });
        true
    }

    fn fix_workshop(&mut self) -> bool {
        let Some(s) = self.fix_state() else { return false };
        let paths: Vec<String> = s.files.iter().map(|f| f.path.clone()).collect();
        let folder = std::path::Path::new(&s.path).parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string());
        self.views.popin = None;
        self.with_writable(paths, t("workshop.title"), move |me, paths| {
            me.views.workshop_paths = Some(paths);
            me.views.workshop_source = folder;
            me.handle(crate::models::app::Msg::Go(crate::models::app::Route::Tags(None)))
        });
        true
    }

    fn fix_write(&mut self) -> bool {
        let Some(s) = self.fix_state() else { return false };
        if s.writing {
            return false;
        }
        let Ok(items) = serde_json::from_value::<Vec<tag_command::TagEditItem>>(serde_json::Value::Array(fix_items(s))) else { return false };
        if items.is_empty() {
            return false;
        }
        s.writing = true;
        s.error = None;
        let (path, title, artist, album) = (s.path.clone(), s.values[0].clone(), s.values[1].clone(), s.values[2].clone());
        let app = self.backend.app.clone();
        self.backend.call(async move { tag_command::write_tags_each(app.clone(), app.state(), items).await }, move |me, r| {
            match r {
                Ok(job) => {
                    me.views.popin = None;
                    me.batch_begin(job, t("batch.writing_tags"));
                    // Le lecteur montre tout de suite ce qui est écrit.
                    let current = me.data.player.path.as_deref() == Some(path.as_str());
                    if let Some(audio) = me.data.player.audio.as_mut().filter(|_| current) {
                        for (tag, v) in [(&mut audio.tags.title, title), (&mut audio.tags.artist, artist), (&mut audio.tags.album, album)] {
                            if !v.trim().is_empty() {
                                *tag = Some(v);
                            }
                        }
                    }
                }
                Err(e) => {
                    let Some(s) = me.fix_state() else { return false };
                    s.writing = false;
                    s.error = Some(e.full());
                }
            }
            true
        });
        true
    }
}
