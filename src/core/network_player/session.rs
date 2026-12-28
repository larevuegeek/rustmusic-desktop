//! Session de lecture sur un lecteur réseau : charge les pistes, suit la position
//! et parle à l'interface avec les mêmes événements que le lecteur local
//! (`playback-preparing`, `playback-ended`, `track-advanced`).

use crate::core::cue::model::frames_to_seconds;
use crate::helper::error::app_error::ErrorCode;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::app::AppHandle;

use super::control::{is_unreachable, Controller, TransportState};
use super::didl::{self, TrackMeta};
use super::discovery::Renderer;
use super::formats;
use super::interfaces::local_ip_toward;
use super::media;
use super::wav_stream::WavPlan;

/// Cadence d'interrogation du lecteur.
const POLL: Duration = Duration::from_millis(500);
/// Sans réponse pendant ce nombre de tours (~5 s), le lecteur est déclaré perdu.
const LOST_AFTER: u32 = 10;

#[derive(Clone)]
struct Loaded {
    path: PathBuf,
    url: String,
    /// Durée lue dans le fichier ; 0 : inconnue.
    seconds: f64,
    /// Converti en WAV pour ce lecteur, et le format d'origine.
    wav: Option<(WavPlan, String)>,
}

#[derive(Default)]
struct State {
    controller: Option<Controller>,
    /// Qui reçoit lecture, pause et seek : la coordinatrice d'un groupe Sonos, sinon le lecteur choisi.
    transport: Option<Controller>,
    /// Types MIME que le lecteur accepte ; `None` tant qu'on ne les a pas demandés.
    sinks: Option<Vec<String>>,
    current: Option<Loaded>,
    /// Piste préparée pour un enchaînement fait par le lecteur.
    next: Option<Loaded>,
    /// Suite annoncée par l'interface avant que la piste en cours soit chargée.
    wanted_next: Option<PathBuf>,
    position: f64,
    duration: f64,
    paused: bool,
    /// Arrêt demandé : la fin qui suit n'est pas une fin de piste.
    user_stopped: bool,
    saw_playing: bool,
    ended_sent: bool,
    /// Début de la lecture annoncé par le lecteur, et secondes avancées depuis.
    playing_since: Option<Instant>,
    heard: f64,
    /// Dernier saut demandé sur ce morceau.
    sought: f64,
    /// Second essai en WAV déjà fait pour ce morceau.
    retried: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    controller: None,
    transport: None,
    sinks: None,
    current: None,
    next: None,
    wanted_next: None,
    position: 0.0,
    duration: 0.0,
    paused: false,
    user_stopped: false,
    saw_playing: false,
    ended_sent: false,
    playing_since: None,
    heard: 0.0,
    sought: 0.0,
    retried: false,
});
/// Change à chaque chargement : l'ancienne boucle d'interrogation s'arrête.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Change à chaque suite annoncée : une préparation dépassée n'est pas envoyée.
static NEXT_SEQ: AtomicU64 = AtomicU64::new(0);
/// Tours d'interrogation à l'arrêt avant toute lecture (~10 s) : chargement raté.
const NEVER_STARTED_AFTER: u32 = 20;
/// Avec une suite préparée, tours à l'arrêt tolérés (~2 s) avant de déclarer la fin : certains
/// lecteurs (WiiM) passent par STOPPED en enchaînant eux-mêmes sur la piste suivante.
const ADVANCE_GRACE: u32 = 4;
/// Tours à l'arrêt (~2 s) avant de croire un lecteur qui annonce lui-même une erreur.
const TROUBLE_AFTER: u32 = 4;
/// Arrêt sans avancer dans ce délai (s) : le lecteur n'a pas su lire le morceau.
const EARLY: f64 = 10.0;
/// Plus court, un arrêt rapide est une fin normale.
const SHORTEST: f64 = 8.0;

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Un lecteur réseau est-il la sortie choisie ?
pub fn is_active() -> bool {
    state().controller.is_some()
}

/// Lecteur choisi : `None` revient à la sortie locale.
pub async fn select(renderer: Option<Renderer>) {
    let previous = {
        let mut s = state();
        // Celui qui jouait vraiment (coordinatrice d'un groupe Sonos, sinon le choisi).
        let previous = s.transport.take().or_else(|| s.controller.take());
        *s = State { controller: renderer.map(Controller::new), ..State::default() };
        previous
    };
    GENERATION.fetch_add(1, Ordering::Relaxed);
    if let Some(old) = previous {
        let _ = old.stop().await;
    }
}

/// Le lecteur choisi, s'il y en a un.
pub fn selected() -> Option<Renderer> {
    state().controller.as_ref().map(|c| c.renderer().clone())
}

/// Un nouveau morceau est chargé : tout ce qu'on savait du précédent est oublié.
fn set_current(loaded: Loaded, duration: f64) {
    let mut s = state();
    s.current = Some(loaded);
    s.next = None;
    s.position = 0.0;
    s.duration = duration;
    s.paused = false;
    s.user_stopped = false;
    s.saw_playing = false;
    s.ended_sent = false;
    (s.playing_since, s.heard, s.sought, s.retried) = (None, 0.0, 0.0, false);
}

fn controller() -> Result<Controller, String> {
    state().controller.clone().ok_or_else(|| ErrorCode::NoPlayerChosen.legacy().to_string())
}

/// Le lecteur qui exécute la lecture (coordinatrice d'un groupe Sonos, sinon le choisi).
fn transport() -> Result<Controller, String> {
    let s = state();
    s.transport.clone().or_else(|| s.controller.clone()).ok_or_else(|| ErrorCode::NoPlayerChosen.legacy().to_string())
}

/// Lance `path` sur le lecteur.
pub async fn play(app: AppHandle, path: PathBuf) -> Result<(), String> {
    let result = start(&app, path).await;
    if result.is_err() {
        let _ = app.emit("playback-preparing", false);
    }
    result
}

async fn start(app: &AppHandle, path: PathBuf) -> Result<(), String> {
    let chosen = controller()?;
    // Le groupe Sonos a pu changer depuis le dernier morceau : on redemande.
    let ctl = match super::sonos::coordinator(chosen.renderer()).await {
        Some(coordinator) => Controller::new(coordinator),
        None => chosen,
    };
    state().transport = Some(ctl.clone());
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let _ = app.emit("playback-preparing", true);

    let (loaded, meta, didl) = prepare(&ctl, &path, false).await?;
    // Une lecture plus récente a été demandée pendant la préparation.
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Ok(());
    }
    set_current(loaded.clone(), meta.duration.unwrap_or(0.0));

    let ctl = match load(&ctl, &loaded.url, &didl, generation).await {
        Ok(()) => ctl,
        // Injoignable : retrouvé sur le réseau (adresse ou port changés), un nouvel essai.
        Err(e) if is_unreachable(&e) => {
            log::warn!("📡 {} injoignable ({e}), recherche sur le réseau", ctl.renderer().name);
            let fresh = rediscover(&ctl).await.ok_or(e)?;
            load(&fresh, &loaded.url, &didl, generation).await?;
            fresh
        }
        // Le lecteur refuse ce contenu : une seule fois, le même morceau en WAV.
        Err(e) if formats::refuses_format(&e) && may_retry(&state()) => match retry_as_wav(&app, &ctl, generation).await {
            Retry::Loaded => ctl,
            Retry::Impossible | Retry::Failed => return Err(e),
        },
        Err(e) => return Err(e),
    };
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Ok(());
    }
    log::info!("📡 Lecture sur {} : {}", ctl.renderer().name, path.display());
    describe_chain(app, &ctl);
    chain_wanted(&ctl).await;

    tokio::spawn(poll(app.clone(), ctl, generation));
    Ok(())
}

/// Suite annoncée pendant le chargement : préparée maintenant, si l'enchaînement est voulu.
async fn chain_wanted(ctl: &Controller) {
    let wanted = state().wanted_next.clone();
    if let Some(next) = wanted.filter(|_| crate::core::player_engine::gapless_enabled()) {
        let seq = NEXT_SEQ.load(Ordering::Relaxed);
        let _ = prepare_next(ctl, &next, seq).await;
    }
}

/// Adresse puis lecture. Certains lecteurs refusent une nouvelle adresse en pleine lecture :
/// arrêt puis nouvel essai.
async fn load(ctl: &Controller, url: &str, didl: &str, generation: u64) -> Result<(), String> {
    if let Err(e) = ctl.set_uri(url, didl).await {
        if is_unreachable(&e) {
            return Err(e);
        }
        log::debug!("📡 Nouvelle adresse refusée, arrêt puis nouvel essai : {e}");
        let _ = ctl.stop().await;
        ctl.set_uri(url, didl).await?;
    }
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Ok(());
    }
    ctl.play().await
}

/// Issue d'un second essai en WAV.
#[derive(PartialEq)]
enum Retry {
    /// Le lecteur a accepté le WAV.
    Loaded,
    /// Rien à convertir, ou pas de WAV pour ce lecteur : il n'a rien reçu.
    Impossible,
    /// Le WAV n'a pas fait mieux.
    Failed,
}

/// Un fichier parti tel quel, jamais réessayé et pas arrêté par l'utilisateur ?
fn may_retry(s: &State) -> bool {
    !s.retried
        && !s.user_stopped
        && s.current.as_ref().is_some_and(|c| c.wav.is_none() && !crate::core::radio::live::is_live_path(&c.path))
}

/// Le lecteur a dit jouer mais n'a pas avancé : format qu'il ne sait pas lire. Une pause ou un
/// morceau très court ne comptent pas.
fn failed_early(s: &State) -> bool {
    let seconds = s.current.as_ref().map_or(0.0, |c| c.seconds);
    let limit = EARLY.min(seconds / 2.0);
    may_retry(s)
        && !s.paused
        && seconds >= SHORTEST
        && s.heard < 1.0
        && s.playing_since.is_some_and(|t| t.elapsed().as_secs_f64() < limit)
}

/// Le morceau en cours a échoué tel quel : le même en WAV, retenu pour ce lecteur et ce format
/// jusqu'à la fermeture de l'application. En cas d'échec, tout redevient comme avant l'essai.
async fn retry_as_wav(app: &AppHandle, ctl: &Controller, generation: u64) -> Retry {
    let (path, sought) = {
        let mut s = state();
        s.retried = true;
        let Some(current) = &s.current else { return Retry::Impossible };
        (current.path.clone(), s.sought)
    };
    let Ok((loaded, meta, didl)) = prepare(ctl, &path, true).await else { return Retry::Impossible };
    let Some((_, format)) = loaded.wav.clone() else { return Retry::Impossible };
    if GENERATION.load(Ordering::Relaxed) != generation {
        return Retry::Impossible;
    }
    log::warn!("📡 {} n'a pas lu {} tel quel, nouvel essai en WAV", ctl.renderer().name, path.display());
    let _ = app.emit("playback-preparing", true);
    let (before, saw_playing) = {
        let s = state();
        (s.current.clone(), s.saw_playing)
    };
    formats::remember_failure(&ctl.renderer().id, &format);
    set_current(loaded.clone(), meta.duration.unwrap_or(0.0));
    {
        let mut s = state();
        (s.sought, s.retried) = (sought, true);
    }
    if let Err(e) = load(ctl, &loaded.url, &didl, generation).await {
        log::warn!("📡 WAV refusé aussi : {e}");
        formats::forget_failure(&ctl.renderer().id, &format);
        if GENERATION.load(Ordering::Relaxed) == generation {
            let mut s = state();
            (s.current, s.saw_playing) = (before, saw_playing);
        }
        if saw_playing {
            let _ = app.emit("playback-preparing", false);
        }
        return Retry::Failed;
    }
    Retry::Loaded
}

/// L'interface montre une chaîne « convertie » : à effacer au morceau suivant s'il part tel quel.
static CHAIN_SHOWN: AtomicBool = AtomicBool::new(false);

/// Dit à l'interface que le morceau en cours part converti. Un fichier envoyé tel quel ne
/// s'annonce pas : c'est le lecteur qui le décode.
fn describe_chain(app: &AppHandle, ctl: &Controller) {
    let wav = state().current.as_ref().and_then(|c| c.wav.clone()).map(|(plan, _)| plan);
    if CHAIN_SHOWN.swap(wav.is_some(), Ordering::Relaxed) || wav.is_some() {
        let chain = wav.map(|plan| {
            serde_json::json!({
                "converted_to": format!("WAV {} bit", plan.bits),
                "source_format": plan.codec,
                "source_sample_rate": plan.source_rate,
                "source_bits": plan.source_bits.unwrap_or(0),
                "source_channels": plan.source_channels,
                "output_sample_rate": plan.rate,
                "output_channels": plan.channels,
                "output_bits": plan.bits,
                "device_name": ctl.renderer().name,
            })
        });
        let _ = app.emit("playback-pipeline", chain);
    }
}

/// Le lecteur ne répond plus : on le cherche sur le réseau par son UDN (son port change
/// après un redémarrage) et on reprend avec sa nouvelle adresse.
async fn rediscover(ctl: &Controller) -> Option<Controller> {
    let id = ctl.renderer().id.clone();
    let found = super::discovery::discover(Duration::from_secs(3)).await.into_iter().find(|r| r.id == id);
    let Some(found) = found else {
        log::warn!("📡 {} introuvable sur le réseau", ctl.renderer().name);
        return None;
    };
    log::info!("📡 {} retrouvé : {}", found.name, found.av_transport);
    let fresh = Controller::new(found);
    let mut s = state();
    if s.controller.as_ref().is_some_and(|c| c.renderer().id == id) {
        s.controller = Some(fresh.clone());
    }
    if s.transport.as_ref().is_some_and(|c| c.renderer().id == id) {
        s.transport = Some(fresh.clone());
    }
    Some(fresh)
}

/// Radio sur le lecteur : il lit lui-même le flux (ni différé, ni titre ICY côté RustMusic).
/// Un Sonos veut ses radios MP3 en `x-rincon-mp3radio://` (il gère alors le flux sans fin).
pub async fn play_stream(app: AppHandle, url: &str, station: &str, codec: Option<&str>, logo: Option<&str>) -> Result<(), String> {
    let chosen = controller()?;
    let ctl = match super::sonos::coordinator(chosen.renderer()).await {
        Some(coordinator) => Controller::new(coordinator),
        None => chosen,
    };
    state().transport = Some(ctl.clone());
    let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
    let _ = app.emit("playback-preparing", true);

    let codec = codec.unwrap_or("mp3").to_ascii_lowercase();
    let sonos = ctl.renderer().manufacturer.to_ascii_lowercase().contains("sonos");
    let uri = match url.split_once("://") {
        Some((_, rest)) if sonos && codec == "mp3" => format!("x-rincon-mp3radio://{rest}"),
        _ => url.to_string(),
    };
    let hls = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase().ends_with(".m3u8");
    let mime = match codec.as_str() {
        _ if hls => "application/vnd.apple.mpegurl",
        "aac" | "aac+" => "audio/aac",
        "ogg" | "vorbis" | "opus" => "application/ogg",
        "flac" => "audio/flac",
        _ => "audio/mpeg",
    };
    let didl = super::didl::broadcast(station, &uri, mime, logo);
    set_current(Loaded { path: PathBuf::from(crate::core::radio::live::LIVE_PATH), url: uri.clone(), seconds: 0.0, wav: None }, 0.0);
    state().wanted_next = None;
    if let Err(e) = ctl.set_uri(&uri, &didl).await {
        log::debug!("📡 Nouvelle adresse refusée, arrêt puis nouvel essai : {e}");
        let _ = ctl.stop().await;
        ctl.set_uri(&uri, &didl).await?;
    }
    ctl.play().await?;
    log::info!("📡 Radio sur {} : {station}", ctl.renderer().name);
    describe_chain(&app, &ctl);
    tokio::spawn(poll(app, ctl, generation));
    Ok(())
}

/// Piste suivante annoncée par l'interface (`None` : plus rien après).
pub async fn set_next(path: Option<PathBuf>) {
    let seq = NEXT_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    state().wanted_next = path.clone();
    let Ok(ctl) = transport() else { return };
    if state().current.is_none() {
        return;
    }
    match path {
        Some(p) if crate::core::player_engine::gapless_enabled() => {
            if let Err(e) = prepare_next(&ctl, &p, seq).await {
                log::debug!("📡 Suite non préparée sur le lecteur : {e}");
            }
        }
        _ => {
            // Suite retirée (fin de file, minuterie) : le lecteur l'oublie aussi.
            if state().next.take().is_some() {
                if let Err(e) = ctl.set_next_uri("", "").await {
                    log::debug!("📡 Suite non effacée sur le lecteur : {e}");
                }
            }
        }
    }
}

/// `seq` : la suite demandée ; si une autre l'a remplacée entre-temps, rien n'est envoyé.
async fn prepare_next(ctl: &Controller, path: &Path, seq: u64) -> Result<(), String> {
    if state().next.as_ref().is_some_and(|n| n.path == path) {
        return Ok(());
    }
    let (loaded, _, didl) = prepare(ctl, path, false).await?;
    if NEXT_SEQ.load(Ordering::Relaxed) != seq {
        return Ok(());
    }
    ctl.set_next_uri(&loaded.url, &didl).await?;
    state().next = Some(loaded);
    Ok(())
}

/// Publie `path` et prépare ses métadonnées. `failed` : le lecteur vient d'échouer dessus tel quel.
async fn prepare(ctl: &Controller, path: &Path, failed: bool) -> Result<(Loaded, TrackMeta, String), String> {
    let host = local_ip_toward(ctl.renderer().ip).ok_or("no local address towards the player")?;
    // Morceau distant : son fichier du cache, déjà complet.
    let file = crate::core::subsonic::stream::cached(path).unwrap_or_else(|| path.to_path_buf());
    let owned = file.clone();
    let delivery = delivery(ctl, &file, failed).await?;
    // Piste CUE ou format qu'il ne lit pas : le lecteur reçoit un extrait, écrit pour lui.
    let (file, mut meta, cover) = tokio::task::spawn_blocking(move || -> Result<_, String> {
        let served = crate::core::cue::passage_file::servable(&owned)?;
        let (mut meta, cover) = read_meta(&owned);
        if served != owned {
            meta.size = std::fs::metadata(&served).ok().map(|m| m.len());
            meta.channels = meta.channels.map(|c| crate::core::cue::passage_file::served_channels(&owned, c));
        }
        Ok((served, meta, cover))
    })
    .await
    .map_err(|e| e.to_string())??;
    let mut wav = None;
    let published = match delivery {
        Delivery::AsIs => media::publish(&file, cover, host).await?,
        Delivery::Renamed(mime) => media::publish_as(&file, &mime, cover, host).await?,
        Delivery::Wav { plan, mime, format } => {
            meta.size = Some(plan.size());
            meta.duration = Some(plan.seconds());
            (meta.sample_rate, meta.bits, meta.channels) = (Some(plan.rate), Some(plan.bits), Some(plan.channels as u32));
            let published = media::publish_wav(&plan, &mime, cover, host).await?;
            wav = Some((plan, format));
            published
        }
    };
    meta.cover_url = published.cover_url.clone();
    let didl = didl::item(&meta, &published.url, &published.mime);
    Ok((Loaded { path: path.to_path_buf(), url: published.url, seconds: meta.duration.unwrap_or(0.0), wav }, meta, didl))
}

/// Sous quelle forme un fichier part vers le lecteur.
enum Delivery {
    /// Le fichier et son type habituel : le lecteur l'annonce, ou n'annonce rien.
    AsIs,
    /// Le fichier, sous le nom que le lecteur donne à son format.
    Renamed(String),
    /// Converti à la volée, `format` étant celui d'origine.
    Wav { plan: WavPlan, mime: String, format: String },
}

/// Tel quel dès que le lecteur annonce ce format ; sinon sous un autre nom, sinon en WAV, sinon
/// l'erreur « format non lu » (DSD…).
async fn delivery(ctl: &Controller, file: &Path, failed: bool) -> Result<Delivery, String> {
    let sinks = sinks(ctl).await;
    let ext = crate::core::cue::passage_file::served_extension(file);
    let known = formats::supports(&sinks, &crate::core::dlna_server::library::sqlite_provider::guess_mime_from_extension(&ext));
    let player = &ctl.renderer().id;
    if known && !failed && !formats::any_failure(player) {
        return Ok(Delivery::AsIs);
    }
    let otherwise = if known { Ok(Delivery::AsIs) } else { Err(ErrorCode::PlayerUnsupportedFormat.legacy().to_string()) };
    // Piste CUE, APE, DTS… : l'extrait est déjà un WAV (ou un DSF).
    if crate::core::cue::passage_file::needs_extract(file) {
        return otherwise;
    }
    let blocking = |e: tokio::task::JoinError| e.to_string();
    let owned = file.to_path_buf();
    let format = tokio::task::spawn_blocking(move || formats::format_of(&owned)).await.map_err(blocking)?;
    if !failed && !formats::has_failed(player, &format) {
        if known {
            return Ok(Delivery::AsIs);
        }
        if let Some(mime) = formats::other_name(&sinks, &format) {
            return Ok(Delivery::Renamed(mime));
        }
    }
    let Some(mime) = formats::wav_name(&sinks).filter(|_| formats::convertible(&format)) else { return otherwise };
    let (owned, max_rate) = (file.to_path_buf(), formats::wav_max_rate(&sinks));
    match tokio::task::spawn_blocking(move || WavPlan::new(&owned, max_rate)).await.map_err(blocking)? {
        Ok(plan) => {
            log::info!("📡 {} converti en WAV {} Hz {} bits pour {}", file.display(), plan.rate, plan.bits, ctl.renderer().name);
            Ok(Delivery::Wav { plan, mime, format })
        }
        Err(e) => {
            log::warn!("📡 Conversion en WAV impossible : {e}");
            otherwise
        }
    }
}

/// Ce que le lecteur annonce lire, demandé une fois par lecteur choisi.
async fn sinks(ctl: &Controller) -> Vec<String> {
    let known = state().sinks.clone();
    if let Some(sinks) = known {
        return sinks;
    }
    let sinks = ctl.sink_protocols().await;
    let mut mimes: Vec<&str> = sinks.iter().filter_map(|s| s.split(':').nth(2)).collect();
    mimes.sort_unstable();
    mimes.dedup();
    log::info!("📡 {} annonce lire : {}", ctl.renderer().name, if mimes.is_empty() { "rien".to_string() } else { mimes.join(", ") });
    state().sinks = Some(sinks.clone());
    sinks
}

/// Titre, artiste, album, format et pochette intégrée, lus dans le fichier.
pub(crate) fn read_meta(path: &Path) -> (TrackMeta, Option<(Vec<u8>, String)>) {
    // Piste CUE : format et pochette du fichier, le reste vient de la feuille.
    if let Some(passage) = crate::core::cue::passage::of(path) {
        let (mut meta, cover) = read_meta(&crate::core::cue::virtual_path::real_file(path));
        meta.duration = match passage.end {
            Some(end) => Some(frames_to_seconds(end - passage.start)),
            None => meta.duration.map(|d| (d - frames_to_seconds(passage.start)).max(0.0)),
        };
        meta.title = passage.title.unwrap_or(meta.title);
        meta.artist = passage.artist;
        meta.album = passage.album;
        meta.album_artist = passage.album_artist;
        return (meta, cover);
    }
    let fallback = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let Ok(file) = crate::core::audio_analyser::audio_analyser::AudioAnalyser::analyse_audio_file(&path.to_path_buf()) else {
        return (TrackMeta { title: fallback, ..Default::default() }, None);
    };
    let tags = file.tags;
    let cover = tags
        .attached_images
        .into_iter()
        .find(|i| !i.image_data.is_empty())
        .map(|i| (i.image_data, i.mime_type));
    let meta = TrackMeta {
        title: tags.title.filter(|t| !t.is_empty()).unwrap_or(fallback),
        artist: tags.artist,
        album: tags.album,
        album_artist: tags.album_artist,
        cover_url: None,
        duration: (file.duration > 0.0).then_some(file.duration as f64),
        size: Some(file.file_size),
        sample_rate: (file.sample_rate > 0).then_some(file.sample_rate),
        bits: (file.bits_per_sample > 0).then_some(file.bits_per_sample),
        channels: (file.channels > 0).then_some(file.channels as u32),
    };
    (meta, cover)
}

/// Lecture / pause.
pub async fn toggle_pause() -> Result<(), String> {
    let ctl = transport()?;
    let paused = state().paused;
    if paused { ctl.play().await? } else { ctl.pause().await? }
    state().paused = !paused;
    Ok(())
}

/// Arrêt demandé : aucune fin de piste ne sera annoncée.
pub async fn stop() -> Result<(), String> {
    {
        let mut s = state();
        s.user_stopped = true;
        s.current = None;
        s.next = None;
    }
    GENERATION.fetch_add(1, Ordering::Relaxed);
    transport()?.stop().await
}

pub async fn seek(seconds: f64) -> Result<(), String> {
    // Noté même si le lecteur refuse : un second essai en WAV reprendra là.
    state().sought = seconds;
    transport()?.seek(seconds).await?;
    state().position = seconds;
    Ok(())
}

/// (position, durée) en secondes, pour la barre de progression.
pub fn progress() -> (f64, f64) {
    let s = state();
    (s.position, s.duration)
}

pub async fn volume() -> Option<u8> {
    controller().ok()?.volume().await.ok().flatten()
}

pub async fn set_volume(volume: u8) -> Result<(), String> {
    controller()?.set_volume(volume).await
}

/// Suit le lecteur : position, enchaînement fait par lui, fin de piste.
async fn poll(app: AppHandle, mut ctl: Controller, generation: u64) {
    let mut failures = 0u32;
    let mut idle = 0u32;
    let mut stopped = 0u32;
    let mut last_state = None;
    loop {
        tokio::time::sleep(POLL).await;
        if GENERATION.load(Ordering::Relaxed) != generation {
            return;
        }
        // L'une après l'autre : certains lecteurs supportent mal deux requêtes à la fois.
        let transport = ctl.transport_info().await;
        let position = ctl.position().await;
        let (Ok((transport, trouble)), Ok(position)) = (transport, position) else {
            failures += 1;
            if failures == LOST_AFTER {
                log::warn!("📡 {} ne répond plus, recherche sur le réseau", ctl.renderer().name);
                if let Some(fresh) = rediscover(&ctl).await {
                    ctl = fresh;
                    failures = 0;
                    continue;
                }
                let _ = app.emit("network-player-lost", ctl.renderer().name.clone());
            }
            continue;
        };
        failures = 0;
        if last_state != Some(transport) {
            log::info!("📡 {} : {transport:?} ({:.0} s)", ctl.renderer().name, position.elapsed.unwrap_or(0.0));
            last_state = Some(transport);
        }
        if GENERATION.load(Ordering::Relaxed) != generation {
            return;
        }

        // Échec sur un fichier parti tel quel : un seul nouvel essai, en WAV.
        let failed = {
            let s = state();
            let silent = matches!(transport, TransportState::Stopped | TransportState::NoMedia);
            let never = !s.saw_playing && (idle + 1 == NEVER_STARTED_AFTER || (trouble && idle + 1 >= TROUBLE_AFTER));
            let at_once = s.saw_playing && !s.ended_sent && position.elapsed.is_some() && failed_early(&s) && (s.next.is_none() || stopped >= ADVANCE_GRACE);
            let skipped = failed_early(&s) && position.elapsed.is_some() && s.next.as_ref().is_some_and(|n| uri_matches(&position.track_uri, &n.url));
            may_retry(&s) && ((silent && (never || at_once)) || skipped)
        };
        if failed {
            let outcome = retry_as_wav(&app, &ctl, generation).await;
            if GENERATION.load(Ordering::Relaxed) != generation {
                return;
            }
            if outcome == Retry::Loaded {
                (idle, stopped, last_state) = (0, 0, None);
                describe_chain(&app, &ctl);
                chain_wanted(&ctl).await;
            }
            if outcome != Retry::Impossible {
                continue;
            }
        }

        let mut events: Vec<(&str, String)> = Vec::new();
        let (mut resume, mut chained) = (None, false);
        {
            let mut s = state();
            // Le lecteur est passé à la piste préparée : c'est un enchaînement.
            let advanced = s.next.as_ref().is_some_and(|n| uri_matches(&position.track_uri, &n.url));
            if advanced {
                log::info!("📡 {} est passé seul à la piste suivante", ctl.renderer().name);
                let next = s.next.take().unwrap();
                events.push(("track-advanced", next.path.to_string_lossy().to_string()));
                s.current = Some(next);
                s.wanted_next = None;
                s.ended_sent = false;
                s.duration = 0.0;
                (s.playing_since, s.heard, s.sought, s.retried) = (Some(Instant::now()), 0.0, 0.0, false);
                chained = true;
            }
            if let Some(e) = position.elapsed {
                s.position = e;
                s.heard = s.heard.max(e - s.sought);
            }
            if let Some(d) = position.duration.filter(|d| *d > 0.0) {
                s.duration = d;
            }
            if !matches!(transport, TransportState::Stopped | TransportState::NoMedia) {
                stopped = 0;
            }
            match transport {
                // Suite préparée : on laisse au lecteur le temps de passer dessus lui-même.
                TransportState::Stopped | TransportState::NoMedia
                    if s.saw_playing && !s.user_stopped && !s.ended_sent && s.next.is_some() && stopped < ADVANCE_GRACE =>
                {
                    stopped += 1;
                }
                TransportState::Playing => {
                    if !s.saw_playing {
                        s.saw_playing = true;
                        s.playing_since = Some(Instant::now());
                        // Second essai : le saut demandé pendant le premier est refait.
                        resume = Some(s.sought).filter(|at| s.retried && *at > 0.0);
                        events.push(("playback-preparing", "false".into()));
                    }
                    s.paused = false;
                }
                TransportState::Paused => s.paused = true,
                TransportState::Stopped | TransportState::NoMedia
                    if s.saw_playing && !s.user_stopped && !s.ended_sent =>
                {
                    s.ended_sent = true;
                    // Le WAV s'arrête aussitôt lui aussi : le format n'était pas en cause.
                    if let Some((_, format)) = s.current.as_ref().filter(|_| s.retried && s.heard < 1.0).and_then(|c| c.wav.as_ref()) {
                        formats::forget_failure(&ctl.renderer().id, format);
                    }
                    log::info!(
                        "📡 Fin de piste sur {} ({})",
                        ctl.renderer().name,
                        if s.next.is_some() { "suite préparée non prise, RustMusic la charge" } else { "RustMusic charge la suite" }
                    );
                    let path = s.current.as_ref().map(|c| c.path.to_string_lossy().to_string()).unwrap_or_default();
                    events.push(("playback-ended", path));
                }
                // Jamais parti : le lecteur a refusé la piste sans le dire.
                TransportState::Stopped | TransportState::NoMedia if !s.saw_playing && !s.user_stopped => {
                    idle += 1;
                    if idle == NEVER_STARTED_AFTER {
                        // Converti sans plus de succès : le format n'était pas en cause.
                        if let Some((_, format)) = s.current.as_ref().and_then(|c| c.wav.as_ref()) {
                            formats::forget_failure(&ctl.renderer().id, format);
                        }
                        events.push(("playback-preparing", "false".into()));
                        events.push(("network-player-error", ErrorCode::PlayerDidNotStart.legacy().to_string()));
                    }
                }
                _ => {}
            }
        }
        if chained {
            describe_chain(&app, &ctl);
        }
        if let Some(at) = resume {
            let _ = ctl.seek(at).await;
        }
        for (name, payload) in events {
            log::debug!("📡 {name} {payload}");
            let _ = match name {
                "playback-preparing" => app.emit(name, false),
                _ => app.emit(name, payload),
            };
        }
    }
}

/// Le lecteur peut réécrire l'adresse (encodage, port) : on compare le jeton.
fn uri_matches(reported: &str, ours: &str) -> bool {
    let token = |u: &str| u.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("").to_string();
    !reported.is_empty() && token(reported) == token(ours)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_our_track_in_a_rewritten_uri() {
        let ours = "http://10.0.0.121:8201/stream/0a1b2c.flac";
        assert!(uri_matches("http://10.0.0.121:8201/stream/0a1b2c.flac", ours));
        assert!(uri_matches("http://10.0.0.121:8201/stream/0a1b2c", ours));
        assert!(!uri_matches("http://10.0.0.121:8201/stream/ffffff.flac", ours));
        assert!(!uri_matches("", ours));
    }
}

#[cfg(test)]
pub(super) mod fake_renderer;
#[cfg(test)]
mod frozen_tests;
#[cfg(test)]
mod wav_tests;
