use crate::helper::error::app_error::ErrorCode;
use std::num::NonZero;
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::{fs::File, path::PathBuf};

use ringbuf::traits::Observer;
use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::units::{TimeBase, Timestamp};
use symphonia::core::{formats::FormatReader, io::MediaSource};

use cpal::traits::{DeviceTrait, StreamTrait};
use ringbuf::{traits::{Producer, Consumer, Split}};
use crate::app::AppHandle;
use std::sync::atomic::{AtomicBool, Ordering, AtomicU8, AtomicU64, AtomicUsize};
use crate::core::audio_decoder::dsd::dff_decoder::DffDecoder;
use crate::core::audio_decoder::dsd::dsd_container::DsdContainerReader;
use crate::core::audio_decoder::dsd::dsd_loop::{self, DsdLoopState};
use crate::core::audio_decoder::dsd::dsd_player::run_dsd_playback;
use crate::core::audio_decoder::dsd::dsf_decoder::DsfDecoder;
use crate::core::audio_format;
use crate::core::audio_player::audio_utils::{adapt_channels, convert_audio_buffer_to_interleaved};
use crate::core::audio_player::sample_store::{SampleStore, Samples, MAX_SAMPLES, PAGE};
use crate::core::audio_player::track_loop::TrackLoop;
use crate::core::audio_resampler::resampler::Resampler;

// ============================================================================
// AUDIO PLAYER - La structure principale
// ============================================================================

#[derive(Debug)]
pub struct AudioPlayer {
    is_paused: Arc<AtomicBool>,
    is_playing: Arc<AtomicBool>,
    is_stopped: Arc<AtomicBool>,
    is_stream_alive: Arc<AtomicBool>,
    pub(crate) current_position: Arc<AtomicU64>, // position en secondes (f64.to_bits())
    total_duration: Arc<AtomicU64>,              // durée totale en secondes (f64.to_bits())
    volume: Arc<AtomicU8>, // 0..100
    selected_device: Arc<Mutex<Option<String>>>,
    seek_position: Arc<AtomicU64>,
}

impl AudioPlayer {
    pub fn new() -> Self {
        Self {
            is_paused: Arc::new(AtomicBool::new(false)),
            is_playing: Arc::new(AtomicBool::new(false)),
            is_stopped: Arc::new(AtomicBool::new(false)),
            is_stream_alive: Arc::new(AtomicBool::new(false)),
            current_position: Arc::new(AtomicU64::new(0.0_f64.to_bits())),
            total_duration: Arc::new(AtomicU64::new(0.0_f64.to_bits())),
            volume: Arc::new(AtomicU8::new(80)),
            selected_device: Arc::new(Mutex::new(None)),
            seek_position: Arc::new(AtomicU64::new(u64::MAX)),
        }
    }

    pub fn set_device(&self, device_name: Option<String>) {
        if let Ok(mut selected) = self.selected_device.lock() {
            *selected = device_name;
        }
    }

    pub fn get_selected_device_name(&self) -> Option<String> {
        self.selected_device.lock().ok().and_then(|d| d.clone())
    }

    pub fn seek_to(&self, position_seconds: f64) {
        // N'écrit que seek_position (signal pour le decoder thread).
        // Ne PAS écrire current_position ici — la Phase 6 le dérivera
        // de current_position_frames une fois le decoder thread mis à jour.
        self.seek_position.store(position_seconds.to_bits(), Ordering::Relaxed);
    }

    pub fn pause(&self) {
        self.is_paused.store(true, Ordering::SeqCst);
        // Pause prolongée : la sortie partagée sera rendue au système.
        crate::core::audio_player::output::shared_engine::pause();
        log::debug!("⏸️ Lecture mise en pause");
    }

    pub fn resume(&self) {
        self.is_paused.store(false, Ordering::SeqCst);
        // Sortie rendue pendant la pause : rouverte, la piste repart au même point.
        crate::core::audio_player::output::shared_engine::resume();
        log::debug!("▶️ Lecture reprise");
    }

    pub fn stop(&self) {
        log::debug!("🛑 Arrêt du lecteur demandé");

        // Active le flag d'arrêt
        self.is_stopped.store(true, Ordering::SeqCst);

        // Attendre que le stream se ferme, avec timeout de 3 secondes
        // Si le thread audio a crash, on ne reste pas bloqué indéfiniment
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while self.is_stream_alive.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(2));
            if std::time::Instant::now() >= deadline {
                log::warn!("⚠️ Timeout stop() — le stream ne s'est pas arrêté en 3s, on force");
                self.is_stream_alive.store(false, Ordering::SeqCst);
                break;
            }
        }

        self.is_paused.store(false, Ordering::SeqCst);
        self.is_playing.store(false, Ordering::SeqCst);

        self.clear_position();

        log::debug!("✅ Lecture arrêtée et réinitialisée");
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused.load(Ordering::SeqCst)
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::SeqCst)
    }

    pub fn get_current_position(&self) -> f64 {

        let bits_read: u64 =  self.current_position.load(Ordering::Relaxed);
        let current_position: f64 = f64::from_bits(bits_read);

        current_position
    }

    pub fn get_total_duration(&self) -> f64 {
        f64::from_bits(self.total_duration.load(Ordering::Relaxed))
    }

    pub fn clear_position(&self) {
        self.current_position.store(0_f64.to_bits(), Ordering::Relaxed);
    }

    pub fn set_volume(&self, volume: u8) {
        self.volume.store(volume.min(100), Ordering::Relaxed);
    }

    pub fn get_volume(&self) -> u8 {
        self.volume.load(Ordering::Relaxed)
    }

    /// Pause prolongée : arrête le morceau et rend le DAC. Sans effet si la lecture a repris.
    pub fn release_if_paused(&self) -> bool {
        if !self.is_playing() || !self.is_paused() {
            return false;
        }
        self.stop();
        // Les moteurs exclusifs gardent le DAC quelques secondes : fermés tout de suite.
        #[cfg(target_os = "windows")]
        crate::core::audio_player::output::close_engine();
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
        crate::core::audio_player::output::dop_engine::teardown_engine();
        log::info!("⏸  Sortie rendue après une pause prolongée");
        true
    }

    /// Lit `file_path`, depuis `start` secondes s'il est donné.
    pub fn play_file(&self, app_handle: AppHandle, file_path: PathBuf, start: Option<f64>) -> Result<(), Box<dyn std::error::Error>> {

        // compare_exchange atomique : si is_playing est false, on le met à true
        // Si un autre thread fait la même chose au même moment, un seul réussit
        // Ça élimine la race condition entre le check et le set
        if self.is_playing.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            log::debug!("⚠️ Lecture déjà en cours, on ignore la demande de lecture");
            return Ok(());
        }

        log::debug!("🎵 Fichier sélectionné : {:?}", file_path);

        self.is_stopped.store(false, Ordering::SeqCst);
        self.is_stream_alive.store(true, Ordering::SeqCst);

        // Clone pour le thread (on garde la pause synchronisée)
        let is_playing_clone: Arc<AtomicBool> = self.is_playing.clone();
        let is_paused_clone: Arc<AtomicBool> = self.is_paused.clone();
        let is_stopped_clone: Arc<AtomicBool> = self.is_stopped.clone();
        let is_stream_alive_clone: Arc<AtomicBool> = self.is_stream_alive.clone();
        let current_position_clone: Arc<AtomicU64> = self.current_position.clone();
        let total_duration_clone: Arc<AtomicU64> = self.total_duration.clone();
        let volume_clone: Arc<AtomicU8> = self.volume.clone();
        let seek_position_clone: Arc<AtomicU64> = self.seek_position.clone();
        let selected_device_name = self.get_selected_device_name();

        // Le décodeur part de `start` : le début du morceau ne s'entend pas.
        let start = start.filter(|s| *s > 0.0);
        self.seek_position.store(start.map_or(u64::MAX, f64::to_bits), Ordering::Relaxed);
        self.current_position.store(start.unwrap_or(0.0).to_bits(), Ordering::Relaxed);

        // Copies pour le garde-fou : ces trois-là partent dans le fil, et il
        // faut pouvoir rattraper son échec depuis l'extérieur.
        let app_handle_guard = app_handle.clone();
        let path_guard = file_path.to_string_lossy().to_string();
        let is_stream_alive_guard = self.is_stream_alive.clone();
        let is_playing_guard = self.is_playing.clone();
        // Le DAC DSD reste tenu pendant l'ouverture du fichier, même sur un disque lent.
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
        let hold = crate::core::audio_player::output::dop_engine::hold();

        std::thread::spawn(move || {
            #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
            let _hold = hold;
            if let Err(e) = Self::play_file_thread(
                app_handle,
                file_path,
                is_paused_clone,
                is_playing_clone,
                is_stopped_clone,
                is_stream_alive_clone,
                current_position_clone,
                total_duration_clone,
                volume_clone,
                selected_device_name,
                seek_position_clone,
            ) {
                log::error!("❌ Erreur lecture fichier: {}", e);

                // Les deux drapeaux sont levés avant le fil, et `play_file_thread`
                // ne les rabaisse qu'à sa fin normale — il a huit sorties
                // d'erreur avant. Sans ça, un fichier illisible ou un
                // périphérique qui refuse la négociation laissait `is_playing`
                // à vrai, donc toute lecture suivante refusée, et
                // `is_stream_alive` à vrai, donc chaque `stop()` bloqué trois
                // secondes.
                is_playing_guard.store(false, Ordering::SeqCst);
                is_stream_alive_guard.store(false, Ordering::SeqCst);

                // Sans ça, un échec de démarrage laisse la barre figée à zéro
                // pour toujours : l'interface attendrait un `false` que plus
                // personne n'émettra.
                let _ = app_handle_guard.emit("playback-preparing", false);
                // Appareil AirPlay injoignable ou occupé : l'utilisateur doit le savoir.
                if crate::core::network_player::airplay::sender::is_active() {
                    let text = e.to_string();
                    // Un cas connu garde son code : il sera traduit tel quel.
                    let text = if crate::helper::error::app_error::ErrorCode::from_legacy(&text).is_some() { text } else { format!("AirPlay: {text}") };
                    let _ = app_handle_guard.emit("network-player-error", text);
                } else {
                    let _ = app_handle_guard.emit("playback-failed", path_guard);
                }
            }
        });

        Ok(())
    }

    pub fn play_file_thread(
        app_handle: AppHandle,
        file_path: PathBuf,
        is_paused: Arc<AtomicBool>,
        is_playing: Arc<AtomicBool>,
        is_stopped: Arc<AtomicBool>,
        is_stream_alive: Arc<AtomicBool>,
        current_position: Arc<AtomicU64>,
        total_duration: Arc<AtomicU64>,
        volume: Arc<AtomicU8>,
        selected_device_name: Option<String>,
        seek_position: Arc<AtomicU64>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Court-circuit DSF/DFF : Symphonia ne sait pas lire DSD,
        // on dispatche vers notre pipeline maison (audio_decoder::dsd).
        // Morceau distant : l'extension de son fichier du cache (le chemin `remote://` n'en a pas).
        // Piste CUE : celle du fichier qui la porte.
        let passage = passage_of(&file_path)?;
        let disk_path = crate::core::cue::virtual_path::real_file(&file_path);
        let ext_lower = crate::core::subsonic::stream::cached(&file_path)
            .unwrap_or_else(|| disk_path.clone())
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.to_ascii_lowercase());

        // Sortie AirPlay choisie : le décodeur produit le 44,1 kHz stéréo qu'elle transporte.
        let airplay = crate::core::network_player::airplay::sender::selected();

        if let Some(ref ext) = ext_lower {
            if ext == "dsf" || ext == "dff" {
                if airplay.is_some() {
                    return Err(ErrorCode::AirplayNoDsd.legacy().into());
                }
                return Self::play_dsd_file_thread(
                    app_handle,
                    file_path,
                    is_paused,
                    is_playing,
                    is_stopped,
                    is_stream_alive,
                    current_position,
                    total_duration,
                    volume,
                    selected_device_name,
                    seek_position,
                );
            }
        }

        // Chemin PCM (Symphonia) : on n'est PLUS en DSD → fermer le moteur DoP
        // s'il tournait encore (libère le DAC, qui repasse en PCM).
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
        crate::core::audio_player::output::dop_engine::teardown_engine();

        log::debug!("Fichier sélectionné : {:?}", file_path);

        // ========== PHASE 1 : PROBE ET INFOS ==========
        let mut hint: Hint = Hint::new();
        if let Some(ext) = disk_path.extension().and_then(|s| s.to_str()) {
            hint.with_extension(ext);
        }

        // Décision pre-load vs streaming direct :
        //   - Pre-load (tout en RAM) si le fichier est sur un mount réseau
        //     (SMB, NFS, GVFS…) OU si le profil audio est Low/Minimal
        //     (utilisateurs en environnement contraint qui ont besoin de
        //     robustesse plutôt que de play instantané).
        //   - Sinon streaming direct depuis le disque (play instantané,
        //     pas de latence à l'appui sur ▶).
        // Chronomètre du démarrage. Il ne coûte qu'un `Instant::now()` par
        // étape, et il est la seule façon de savoir laquelle traîne — les
        // suppositions se sont déjà trompées une fois.
        let mut startup =
            crate::core::audio_player::startup_timer::StartupTimer::new();

        // ─── La barre de progression attend le premier échantillon ───
        //
        // `play_file` lance ce fil puis rend la main aussitôt : l'interface
        // croit donc la lecture commencée alors que rien n'a démarré. Elle
        // animait la barre pendant les deux secondes d'ouverture du
        // périphérique, puis la voyait revenir à zéro quand la vraie position
        // arrivait.
        //
        // Le signal existait déjà, mais n'était émis que par le pré-décodage du
        // profil Minimal. En le posant ici, **tous** les chemins en bénéficient
        // — WASAPI exclusif, CPAL partagé, DSD, DoP — et le `false` est déjà
        // émis par chacun au moment où le son commence réellement.
        let _ = app_handle.emit("playback-preparing", true);

        // Radio en direct : flux sans fin, lu depuis le tampon de différé.
        let live_reader = crate::core::radio::live::reader(&file_path);
        let live = live_reader.is_some();
        if live {
            if let Some(ext) = crate::core::radio::live::format_hint() {
                hint.with_extension(ext);
            }
        }

        let pipeline_profile = crate::core::audio_player::audio_quality::current_profile();
        // Piste CUE : jamais, tout l'album serait lu pour un seul morceau.
        // Ni un fichier énorme, qui remplirait la mémoire : le décodeur prend assez d'avance.
        let needs_preload = passage.is_none()
            && std::fs::metadata(&disk_path).is_ok_and(|m| m.len() <= PRELOAD_BYTES)
            && (!live && crate::core::system::detect::is_network_path(&file_path)
                || matches!(
                    pipeline_profile,
                    crate::core::audio_player::audio_quality::AudioQualityProfile::Low
                        | crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal
                ));

        // Épisode de podcast encore en téléchargement : lu pendant qu'il arrive.
        let growing = crate::core::podcast::download::reader(&file_path).transpose()?;
        // Morceau d'un serveur : son fichier du cache, peut-être encore en route.
        let remote_file = crate::core::subsonic::stream::cached(&file_path);
        let remote = crate::core::subsonic::stream::open(&file_path).transpose()?;
        let arriving = growing.is_some() || remote_file.as_ref().is_some_and(|f| crate::core::podcast::download::get(f).is_some());

        let source: Box<dyn MediaSource> = if let Some(source) = live_reader {
            log::info!("📻 Radio en direct");
            Box::new(source)
        } else if let Some(source) = growing {
            log::info!("🎙️  Lecture pendant le téléchargement");
            Box::new(source)
        } else if let Some((source, ext)) = remote {
            log::info!("☁️  Morceau distant {}", if arriving { "lu pendant le téléchargement" } else { "lu depuis le cache" });
            if let Some(ext) = ext {
                hint.with_extension(&ext);
            }
            source
        } else if needs_preload {
            let bytes: Vec<u8> = std::fs::read(&file_path)?;
            log::info!(
                "📥 Fichier pré-chargé en RAM : {} MB ({})",
                bytes.len() / (1024 * 1024),
                if crate::core::system::detect::is_network_path(&file_path) {
                    "réseau"
                } else {
                    "profil contraint"
                }
            );
            Box::new(std::io::Cursor::new(bytes))
        } else {
            Box::new(File::open(&disk_path)?)
        };

        startup.mark("ouverture du fichier");

        // Fichier entier : la longueur que son en-tête tait ou fausse est rétablie.
        let mut format: Box<dyn FormatReader> = if live || arriving {
            audio_format::open::probe(source, &hint)?
        } else {
            audio_format::open::open(source, &hint)?
        };

        // L'analyse du conteneur lit les en-têtes et les tags : sur un fichier
        // sans index, elle peut parcourir un mégaoctet avant de conclure.
        startup.mark("analyse du conteneur");

        // ─── Replay Gain ───
        // Lu ici parce que les tags sont déjà décodés par le probe : aucun
        // accès disque ni BDD supplémentaire. Appelé même quand le fichier
        // n'a pas de tags, pour ne pas garder le facteur du morceau précédent.
        {
            let mut metadata = format.metadata();
            let info = crate::core::audio_metadata::tag_format::revisions::file_tags(&mut metadata)
                .map(|tags| crate::core::audio_player::replay_gain::from_metadata(&tags))
                .unwrap_or_default();
            crate::core::audio_player::replay_gain::apply_track(info);
        }

        // Piste CUE : la suite ne voit que son passage.
        if let Some(passage) = &passage {
            format = Box::new(crate::core::audio_player::passage::PassageReader::open(format, passage)?);
        }
        let is_passage = passage.is_some();

        let track: &symphonia::core::formats::Track = format
            .tracks()
            .iter()
            .find(|t| {
                t.codec_params
                    .as_ref()
                    .and_then(|c| c.audio())
                    .map_or(false, |a| a.sample_rate.is_some())
            })
            .ok_or("no audio track")?;

        let track_id: u32 = track.id;
        let codec_params: AudioCodecParameters = track
            .codec_params
            .as_ref()
            .and_then(|c| c.audio())
            .cloned()
            .ok_or("missing codec parameters")?;
        let source_sample_rate: u32 = codec_params.sample_rate
            .ok_or("no sample rate in the file")?;
        let channels: usize = codec_params.channels.as_ref()
            .ok_or("no channel info in the file")?.count();

        // Durée : `duration` (en unités de timebase) prioritaire, sinon
        // fallback num_frames / sample_rate (timing déplacé sur Track en 0.6).
        let mut total_secs: Option<f64> = None;
        if let (Some(dur), Some(tb)) = (track.duration, track.time_base) {
            total_secs = tb
                .calc_time(Timestamp::from(dur.get() as i64))
                .map(|t| t.as_secs_f64());
        }
        if total_secs.is_none() {
            if let Some(n_frames) = track.num_frames {
                total_secs = Some(n_frames as f64 / source_sample_rate as f64);
            }
        }
        // MP3 sans index en cours de téléchargement : la durée annoncée par le flux.
        if total_secs.is_none() {
            let file = remote_file.as_deref().unwrap_or(&file_path);
            total_secs = crate::core::podcast::download::get(file).and_then(|d| d.duration_hint);
        }
        // Inconnue : 0, jamais celle du morceau précédent.
        total_duration.store(total_secs.unwrap_or(0.0).to_bits(), Ordering::Relaxed);
        if let Some(secs) = total_secs {
            log::debug!("🕒 Durée totale détectée : {:.2} secondes", secs);
        } else {
            log::debug!("⚠️ Impossible de déterminer la durée totale");
        }

        // ========== PHASE 2 : CONFIGURATION SORTIE ==========
        let host: cpal::Host = cpal::default_host();
        let device: cpal::Device = crate::core::audio_player::output::device_lookup::choose(
            &host,
            selected_device_name.as_deref(),
        )?;

        log::debug!("Output device: {:?}", device.description());

        let output_config: cpal::SupportedStreamConfig = device.default_output_config()?;
        startup.mark("recherche du périphérique");
        let mut output_sample_rate: u32 = output_config.sample_rate();
        let mut output_channels: u16 = output_config.channels();
        log::info!(
            "🔊 CPAL device negotiated : {} Hz × {} ch · sample format {:?} · buffer config {:?}",
            output_sample_rate,
            output_channels,
            output_config.sample_format(),
            output_config.buffer_size()
        );

        // ─── Nom complet du device CPAL "Nom (Fabricant/Pilote)" ───
        // Nécessaire tôt : sert au matching WASAPI (le nom brut seul est
        // ambigu) ET à la pipeline info. Identique au display_name de
        // device_command pour que la sélection UI corresponde.
        let device_name = device
            .description()
            .ok()
            .map(|d| {
                let name = d.name().to_string();
                match (d.manufacturer(), d.driver()) {
                    (Some(mfr), _) => format!("{} ({})", name, mfr),
                    (_, Some(drv)) => format!("{} ({})", name, drv),
                    _ => name,
                }
            })
            .unwrap_or_else(|| "Périphérique audio".to_string());
        // Nom qui désigne la carte des sorties exclusives (Linux) : la sortie
        // choisie, même quand sa sortie PipeWire a disparu le temps d'une lecture
        // exclusive (CPAL s'est alors rabattu sur la sortie système).
        #[cfg(target_os = "linux")]
        let card_name = selected_device_name.clone().unwrap_or_else(|| device_name.clone());
        #[cfg(not(target_os = "linux"))]
        let card_name = device_name.clone();

        // ─── Pré-négociation WASAPI (Windows) : pilote le décodeur au rate
        // natif du DAC pour une vraie sortie bit-perfect ───
        // Le décodeur resample source → output_sample_rate. Pour du
        // bit-perfect, on veut que ce rate soit celui que WASAPI jouera
        // (idéalement le rate source, sinon le meilleur rate accepté par le
        // DAC en exclusive). On négocie DONC ici, avant de configurer le
        // décodeur, et on override output_sample_rate/channels en conséquence.
        #[cfg(target_os = "windows")]
        {
            use crate::core::audio_player::output;
            if airplay.is_none() && matches!(output::current_preference(), output::AudioBackend::WasapiExclusive) {
                match crate::core::audio_player::audio_output_wasapi::try_negotiate_exclusive_format(
                    source_sample_rate,
                    channels as u16,
                    Some(device_name.clone()),
                ) {
                    Ok(fmt) => {
                        log::info!(
                            "🎚️  WASAPI pré-négocié : décodeur piloté à {} Hz / {} ch (au lieu de {} Hz / {} ch CPAL)",
                            fmt.sample_rate, fmt.channels, output_sample_rate, output_channels
                        );
                        output_sample_rate = fmt.sample_rate;
                        output_channels = fmt.channels;
                    }
                    Err(e) => {
                        log::warn!(
                            "🎚️  WASAPI pré-négociation échouée ({}), décodeur reste au rate CPAL {} Hz",
                            e, output_sample_rate
                        );
                    }
                }
            }
        }

        startup.mark("négociation exclusive");

        // ─── Pré-négociation ALSA / CoreAudio : même raison que WASAPI ───
        // La sortie exclusive ouvre le DAC au rate source ; le décodeur doit le produire.
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        if airplay.is_none() && crate::core::audio_player::output::exclusive_at_source_rate(&card_name, source_sample_rate, output_channels) {
            log::info!(
                "🎚️  Exclusif pré-négocié : décodeur piloté à {} Hz / {} ch (au lieu de {} Hz)",
                source_sample_rate, output_channels, output_sample_rate
            );
            output_sample_rate = source_sample_rate;
        }

        // CPAL buffer size : sur VM / Minimal profile on demande un buffer
        // BEAUCOUP plus gros (~500 ms) pour absorber les délais de scheduling.
        // ATTENTION : tous les drivers ne supportent pas BufferSize::Fixed
        // (ex : certaines configs PulseAudio refusent, ou la valeur dépasse
        // la plage supportée par le device). On RETRY avec Default si Fixed échoue.
        if airplay.is_some() {
            output_sample_rate = crate::core::network_player::airplay::sender::SAMPLE_RATE;
            output_channels = crate::core::network_player::airplay::sender::CHANNELS;
        }

        let profile_for_cpal = crate::core::audio_player::audio_quality::current_profile();
        let desired_buffer_size = match profile_for_cpal {
            crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal => {
                Some((output_sample_rate as f32 * 0.5) as u32) // 500 ms
            }
            crate::core::audio_player::audio_quality::AudioQualityProfile::Low => {
                Some((output_sample_rate as f32 * 0.2) as u32) // 200 ms
            }
            _ => crate::core::audio_player::output::device_lookup::sound_server_period(
                &host,
                output_sample_rate,
            ),
        };

        // Clamp dans la range supportée par le device. Si le device n'accepte
        // pas Fixed (ex: certains drivers Intel HDA virtuels), on retombe sur
        // Default pour éviter un build_output_stream qui échoue.
        let buffer_size_choice = match (desired_buffer_size, output_config.buffer_size()) {
            (Some(n), cpal::SupportedBufferSize::Range { min, max }) => {
                let clamped = n.clamp(*min, *max);
                if clamped != n {
                    log::info!(
                        "🔊 Buffer demandé {} clampé à {} (range device {}-{})",
                        n, clamped, min, max
                    );
                }
                cpal::BufferSize::Fixed(clamped)
            }
            (Some(n), cpal::SupportedBufferSize::Unknown) => {
                // Range inconnue : on tente Fixed mais on saura pas si ça passe.
                log::info!(
                    "🔊 Buffer demandé {} (range device inconnue, fallback Default si échec)",
                    n
                );
                cpal::BufferSize::Fixed(n)
            }
            _ => cpal::BufferSize::Default,
        };

        let config: cpal::StreamConfig = cpal::StreamConfig {
            channels: output_channels,
            sample_rate: output_sample_rate,
            buffer_size: buffer_size_choice,
        };

        log::debug!(
            "🎚️  Config sortie: {} Hz, {} canaux / Source : {} Hz, {} canaux",
            output_sample_rate, output_channels, source_sample_rate, channels
        );

        // La pipeline info sera émise APRÈS la création du backend audio
        // (WASAPI peut négocier ses propres rate/channels/device_name).

        // ========== PHASE 3 : BUFFERS ==========
        // 1. La source actuelle (0 = LiveDecode, 1 = FullBuffer)
        let current_source: Arc<AtomicU8> = Arc::new(AtomicU8::new(0));

        // 2. Le Ring Buffer (remplace le TripleBuffer)
        // Taille pilotée par le profil de qualité (1s / 1.5s / 2s) pour
        // absorber les stalls CPU. Auto-ajustement VM ↔ natif.
        let profile_sym = crate::core::audio_player::audio_quality::current_profile();
        let ring_secs_sym = profile_sym.ring_buffer_seconds();
        let ring_buffer_capacity: usize = ((output_sample_rate as f32 * ring_secs_sym) as usize)
            * output_channels as usize;
        let ring_buffer: ringbuf::SharedRb<ringbuf::storage::Heap<f32>> = ringbuf::HeapRb::<f32>::new(ring_buffer_capacity);
        let (producer, consumer) = ring_buffer.split();

        log::debug!(
            "🔁 RingBuffer créé avec une capacité de {} samples (~{:.1}s @ {}Hz {}ch, profile {:?})",
            ring_buffer_capacity, ring_secs_sym, output_sample_rate, output_channels, profile_sym,
        );

        // 3. Le Full Buffer (remplace le Mutex<AudioFullBuffer>)
        // On sépare les données (RwLock) du curseur de lecture (Atomic)
        // Le RwLock est "safe" ici car une fois le fichier entièrement décodé,
        // le thread audio ne fera que des `.read().unwrap()`, ce qui n'est pas bloquant entre lecteurs.
        let store_owner = next_store_owner();
        let full_buffer_data = Arc::new(RwLock::new(SampleStore::owned_by(store_owner)));
        let full_buffer_cursor: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));
        let is_full_buffer_ready: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));

        // 4. Position de lecture (remplace le Mutex<f64>)
        // En lock-free, on préfère compter les samples (entiers) avec un AtomicUsize.
        // Tu pourras convertir ça en secondes côté interface : frames / sample_rate
        let current_position_frames: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(0));

        // 5. Seek pending — atomique dédiée pour communiquer la target d'un seek
        // entre Phase 6 (loop de fin de lecture) et le callback CPAL. Utilisée
        // uniquement en mode FullBuffer (post pre-decode) : Phase 6 ne peut
        // pas écrire current_position_frames directement car le callback CPAL
        // l'écrit aussi (auto-update depuis cursor) → race condition. Avec
        // cet atomique dédié single-writer (Phase 6) single-reader (CPAL),
        // pas de race possible. Valeur MAX = aucun seek en attente.
        let pending_seek_frames: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(usize::MAX));

        // ========== PHASE 4 : LANCER LE DECODER THREAD ==========
        let need_resampling: bool = source_sample_rate != output_sample_rate;
        log::debug!(
            "🔄 Resampling nécessaire: {}",
            if need_resampling { "OUI" } else { "NON" }
        );

        let is_stopped_clone_decoder: Arc<AtomicBool> = is_stopped.clone();
        let current_source_clone_decoder: Arc<AtomicU8> = current_source.clone();
        let current_position_frames_decoder: Arc<AtomicUsize> = current_position_frames.clone();
        let full_buffer_cursor_decoder: Arc<AtomicUsize> = full_buffer_cursor.clone();
        let full_buffer_data_writer = full_buffer_data.clone();
        let is_full_buffer_ready_writer: Arc<AtomicBool> = is_full_buffer_ready.clone();
        let seek_position_decoder: Arc<AtomicU64> = seek_position.clone();
        let seek_flush: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let seek_flush_decoder: Arc<AtomicBool> = seek_flush.clone();
        let total_duration_for_decoder: Arc<AtomicU64> = total_duration.clone();
        // Boucle A-B : ses bornes, en images de la sortie.
        let loops = crate::core::audio_player::track_loop::begin(&file_path, output_sample_rate);
        let loops_decoder = loops.clone();

        // Extraits pour la pipeline info émise après audio_output.start() —
        // codec_params est déplacé dans le thread décodeur juste après.
        let pipeline_codec = codec_params.codec;
        // Inconnue : affichée 16, mais jamais comptée bit-perfect.
        let depth = crate::core::audio_player::pipeline_info::source_bit_depth(&codec_params);
        let pipeline_source_bits = depth.unwrap_or(16);

        let window = store_window(f64::from_bits(total_duration.load(Ordering::Relaxed)), output_sample_rate, output_channels);
        let decoder_handle: JoinHandle<Result<(), String>> = std::thread::spawn(move || {
            decode_thread(
                format,
                codec_params,
                track_id,
                source_sample_rate,
                output_sample_rate,
                channels,
                output_channels,
                producer, // On passe directement le RingBuffer
                full_buffer_data_writer,
                is_full_buffer_ready_writer,
                current_source_clone_decoder,
                current_position_frames_decoder,
                full_buffer_cursor_decoder,
                is_stopped_clone_decoder,
                seek_position_decoder,
                source_sample_rate,
                seek_flush_decoder,
                total_duration_for_decoder,
                arriving,
                live,
                is_passage,
                loops_decoder,
                window,
            )
        });

        // ========== PHASE 5 : DEMARRAGE DU STREAM ==========

        // Stratégie d'attente selon le profil :
        //   - Minimal : on attend que le décodeur ait FINI ENTIÈREMENT (pre-decode
        //     complet en RAM). Une fois fini, CPAL ne fera plus aucun décodage,
        //     juste du memcpy depuis le full_buffer. Garantit la lecture sur les
        //     VMs / CPU saturé où le décodage temps-réel ne tient pas.
        //   - Autres profils : on attend juste 10% de pré-remplissage du ring
        //     buffer, démarrage rapide (~50-300ms).
        let force_full_decode = matches!(
            profile_sym,
            crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal
        );

        if force_full_decode {
            log::info!("⏳ Profil Minimal : pré-décodage complet du fichier en RAM avant lecture...");
            let _ = app_handle.emit("playback-preparing", true);
            let preparing_start = std::time::Instant::now();

            // Estimation du total decodé (f32 stéréo) = durée × rate × ch × 4 octets.
            let total_duration_secs = f64::from_bits(total_duration.load(Ordering::Relaxed));
            let total_bytes = ((total_duration_secs.max(0.0)
                * output_sample_rate as f64
                * output_channels as f64
                * 4.0) as u64)
                .min(window as u64 * 4);

            // Poll jusqu'à la fin du décodage, ou d'un long morceau : la fenêtre pleine, la
            // suite se décode pendant la lecture.
            let mut last_emit = std::time::Instant::now();
            while !decoder_handle.is_finished()
                && full_buffer_data.read().is_ok_and(|fb| !fb.is_complete() && fb.held() + PAGE < window)
            {
                if is_stopped.load(Ordering::Relaxed) {
                    log::debug!("⏹ Stop demandé pendant la préparation");
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));

                // Emit progress toutes les 200 ms (cohérent avec le polling
                // d'autres tâches dans la StatusBar).
                if last_emit.elapsed().as_millis() >= 200 {
                    last_emit = std::time::Instant::now();
                    let decoded_bytes = full_buffer_data
                        .read()
                        .map(|fb| Samples::len(&*fb) as u64 * 4)
                        .unwrap_or(0);
                    let _ = app_handle.emit(
                        "playback-preparing-progress",
                        serde_json::json!({
                            "decoded_bytes": decoded_bytes,
                            "total_bytes": total_bytes,
                        }),
                    );
                }
            }

            log::info!(
                "✅ Pré-décodage terminé en {:.2}s",
                preparing_start.elapsed().as_secs_f64()
            );

            // Force le mode FullBuffer : CPAL lira directement depuis full_buffer_data.
            is_full_buffer_ready.store(true, Ordering::Relaxed);
            current_source.store(1, Ordering::Relaxed);

            let _ = app_handle.emit("playback-preparing", false);
        } else {
            startup.mark("lancement du décodeur");
            log::debug!("⏳ Attente du premier bloc audio...");
            let start_wait: std::time::Instant = std::time::Instant::now();

            loop {
                let source_mode: u8 = current_source.load(Ordering::Relaxed);
                if source_mode == 1 || consumer.occupied_len() > ring_buffer_capacity / 10 {
                    log::debug!("✅ Premier bloc prêt après {:?}", start_wait.elapsed());
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
                if start_wait.elapsed().as_secs() > 2 {
                    log::debug!("⚠️ Timeout d'attente du premier bloc, démarrage quand même...");
                    break;
                }
            }
        }

        is_playing.store(true, Ordering::SeqCst);

        // ─── Backend audio (CPAL shared OU WASAPI exclusive) ───
        // Déléguée au module `output` qui résout la préférence utilisateur
        // (toggle dans Réglages), tente WASAPI avec fallback automatique
        // sur CPAL si la négociation échoue, et expose le trait AudioOutput.
        use crate::core::audio_player::output;
        let playback_atomics = output::PlaybackAtomics {
            is_paused: is_paused.clone(),
            is_stopped: is_stopped.clone(),
            volume: volume.clone(),
            current_position_frames: current_position_frames.clone(),
        };
        let promotion_armed = Arc::new(AtomicBool::new(false));
        let symphonia_shared = output::SymphoniaSharedState {
            full_buffer_data: full_buffer_data.clone(),
            full_buffer_cursor: full_buffer_cursor.clone(),
            is_full_buffer_ready: is_full_buffer_ready.clone(),
            current_source: current_source.clone(),
            seek_flush: seek_flush.clone(),
            pending_seek_frames: pending_seek_frames.clone(),
            output_channels,
            promotion_armed: promotion_armed.clone(),
            loops: loops.clone(),
        };
        let loop_source = symphonia_shared.clone();

        startup.mark("premier bloc décodé");

        // Windows renégocie depuis les canaux source ; ailleurs, la sortie exclusive
        // ouvre ceux que produit le décodeur (pré-négociés plus haut).
        #[cfg(target_os = "windows")]
        let open_channels = channels as u16;
        #[cfg(not(target_os = "windows"))]
        let open_channels = output_channels;
        let (mut audio_output, fallback) = match airplay {
            Some(airplay_device) => (output::create_airplay_output(airplay_device, playback_atomics, symphonia_shared, consumer), None),
            None => output::create_symphonia_output(
                output::current_preference(),
                source_sample_rate,
                open_channels,
                device,
                config,
                device_name.clone(),
                card_name,
                playback_atomics,
                symphonia_shared,
                consumer,
            )
            .map_err(|e| -> Box<dyn std::error::Error> { format!("AudioOutput: {e}").into() })?,
        };

        // Ouverture du périphérique et négociation du format. En mode exclusif,
        // c'est ici que le pilote reprend la main sur la carte — et que le DAC
        // se verrouille sur la fréquence, ce qui n'est pas instantané.
        startup.mark("ouverture du périphérique");

        audio_output
            .start()
            .map_err(|e| -> Box<dyn std::error::Error> { format!("AudioOutput start: {e}").into() })?;

        startup.mark("démarrage du flux");
        startup.finish(audio_output.backend().display_name());
        // AirPlay : titre, artiste et pochette sur l'écran de l'appareil.
        crate::core::network_player::airplay::sender::now_playing(file_path.clone());

        log::debug!("▶️ Lecture en cours via {}", audio_output.backend().display_name());

        // ─── Pipeline info to the frontend (for the player status bar) ───
        // Émise après la création du backend pour refléter les vraies valeurs
        // (WASAPI exclusive matche typiquement le source rate, CPAL shared
        // utilise le sample rate configuré du device Windows).
        let profile_for_pipeline = crate::core::audio_player::audio_quality::current_profile();
        let effective_output_rate = audio_output.output_sample_rate();
        let effective_output_channels = audio_output.output_channels();
        let effective_device_name = audio_output.device_name().to_string();
        let backend_label = audio_output.backend().display_name().to_string();
        // Bit-perfect : exclusif au rate et aux canaux source, source entière sans perte, Replay Gain neutre.
        // Le volume, lui, est vérifié par l'interface.
        let source_channels = channels as u16;
        let bit_perfect = audio_output.backend().is_bit_perfect_capable()
            && effective_output_rate == source_sample_rate
            && (effective_output_channels == source_channels || (source_channels == 1 && effective_output_channels == 2))
            && crate::core::audio_player::pipeline_info::is_lossless_integer(pipeline_codec)
            && depth.is_some_and(|b| b <= audio_output.bits_exacts())
            && crate::core::audio_player::replay_gain::current_factor() == 1.0;
        crate::core::audio_player::pipeline_info::PlaybackPipelineInfo {
            source_format: crate::core::audio_player::pipeline_info::symphonia_format_label(
                pipeline_codec,
            )
            .to_string(),
            source_sample_rate,
            source_bits: pipeline_source_bits,
            source_channels: channels as u8,
            intermediate_pcm_rate: None,
            dsd_filter_taps: None,
            dsd_decimation: None,
            output_sample_rate: effective_output_rate,
            output_channels: effective_output_channels as u8,
            device_name: effective_device_name,
            resampler_active: source_sample_rate != effective_output_rate,
            quality_profile: format!("{:?}", profile_for_pipeline).to_lowercase(),
            backend: backend_label,
            bit_perfect,
            fallback,
        }
        .emit(&app_handle);

        // Safety : re-émettre preparing: false après le démarrage effectif
        // de CPAL au cas où le précédent emit (Minimal pre-decode) aurait été
        // perdu ou doublé par le frontend.
        let _ = app_handle.emit("playback-preparing", false);

        // ========== PHASE 6 : ATTENTE FIN ==========

        // Long morceau : son décodeur attend en fin de fichier, un saut hors de la fenêtre le relance.
        let mut waiting_decoder = Self::track_decoder(decoder_handle, &full_buffer_data, &current_position_frames, &current_position, output_sample_rate);
        // Le tampon est complet : un tampon vide est désormais une vraie fin.
        promotion_armed.store(true, Ordering::Release);

        // ─── Préchargement de la piste suivante (« troisième tampon ») ───
        // Lancé ICI, une fois le décodeur de la piste courante terminé : la
        // lecture se poursuit depuis la RAM, le CPU est donc libre, et il
        // reste toute la durée restante du morceau pour décoder la suite.
        // Chemin Symphonia uniquement, et jamais en profil Minimal (qui a sa
        // propre stratégie de pré-décodage).
        let mut preload_handle: Option<JoinHandle<()>> = None;
        let preload_fmt = crate::core::audio_player::preload::StreamFormat {
            source_rate: source_sample_rate,
            source_channels: channels,
            output_rate: output_sample_rate,
            output_channels,
        };
        let can_preload =
            crate::core::audio_player::preload::gapless_enabled() && !force_full_decode;

        // Chemin de la piste réellement en cours : change à chaque promotion.
        let mut playing_path: PathBuf = file_path.clone();
        // Dernière annonce pour laquelle un décodage a été lancé, pour ne pas
        // relancer le même en boucle.
        let mut preload_attempted: Option<PathBuf> = None;
        log::debug!(
            "📦 Phase 6 : can_preload={} annoncé={:?}",
            can_preload,
            crate::core::audio_player::preload::announced_next()
        );

        // ⭐ CRITIQUE: Attendre que le FullBuffer soit complètement lu
        // Le decoder est terminé mais il reste peut-être des données dans le buffer
        log::debug!("⏳ Attente de la fin de lecture du buffer...");

        loop {
            // Cadence adaptative : dès qu'une piste est prête à être promue on
            // resserre le pas, car la fenêtre pour enchaîner sans blanc ne dure
            // que le temps du tampon système (10-40 ms).
            let poll_ms = if crate::core::audio_player::preload::is_ready() {
                5
            } else {
                100
            };
            std::thread::sleep(std::time::Duration::from_millis(poll_ms));

            // ─── Lancement paresseux du préchargement ───
            // Évalué à chaque tour plutôt qu'une seule fois : l'annonce du
            // frontend peut arriver après le début de la lecture, changer en
            // cours de route, ou n'arriver qu'après une promotion.
            if can_preload {
                if preload_handle.as_ref().map_or(false, |h| h.is_finished()) {
                    if let Some(h) = preload_handle.take() {
                        let _ = h.join();
                    }
                }
                let announced = crate::core::audio_player::preload::announced_next();
                if preload_handle.is_none()
                    && announced.is_some()
                    && announced != preload_attempted
                    && !crate::core::audio_player::preload::is_ready()
                {
                    preload_attempted = announced;
                    let fmt = preload_fmt;
                    let stop_flag = is_stopped.clone();
                    preload_handle = std::thread::Builder::new()
                        .name("rustmusic-preload".into())
                        .spawn(move || {
                            crate::core::audio_player::preload::run_preload(fmt, stop_flag);
                        })
                        .ok();
                }
            }

            // ─── SEEK pendant Phase 6 (decoder mort, FullBuffer en lecture) ───
            // Le decoder thread est terminé : la lecture audio est intégralement
            // pilotée par le callback CPAL qui lit `full_buffer_data` à
            // l'offset `full_buffer_cursor`. Pour seek, on écrit directement
            // le nouveau curseur, et on signale `seek_flush` pour que CPAL
            // vide ce qu'il a en cours (fade-in + silence le prochain
            // callback). On passe AUSSI par `pending_seek_frames` pour que
            // CPAL re-confirme la position (au cas où sa boucle d'auto-update
            // de `current_position_frames` lui ferait écraser notre écriture).
            // Décodeur encore là : c'est lui qui traite les sauts.
            if waiting_decoder.as_ref().is_some_and(JoinHandle::is_finished) {
                join_decoder(waiting_decoder.take());
            }
            let seek_bits = seek_position.load(Ordering::Relaxed);
            if seek_bits != u64::MAX && waiting_decoder.is_none() {
                seek_position.store(u64::MAX, Ordering::Relaxed);
                let total_dur = f64::from_bits(total_duration.load(Ordering::Relaxed));
                let seek_seconds = seek_target(f64::from_bits(seek_bits), total_dur);
                let kept_from = full_buffer_data.read().map_or(0, |fb| fb.start()).div_ceil(output_channels.max(1) as usize);
                let new_frames = ((seek_seconds * output_sample_rate as f64) as usize).max(kept_from);
                let new_cursor = new_frames * output_channels as usize;

                // 1. Curseur FullBuffer : déplacement direct. Phase 6 est le
                //    seul writer (decoder mort, CPAL fait fetch_add depuis
                //    cette nouvelle base).
                full_buffer_cursor.store(new_cursor, Ordering::Release);

                // 2. Pending seek : indique à CPAL la cible exacte pour qu'il
                //    re-sync current_position_frames même si son auto-update
                //    a déjà tourné.
                pending_seek_frames.store(new_frames, Ordering::Release);

                // 3. Position frontend : maj immédiate pour que la UI ne
                //    revienne pas en arrière le temps que CPAL re-store.
                current_position_frames.store(new_frames, Ordering::Release);
                let new_pos_secs = new_frames as f64 / output_sample_rate as f64;
                current_position.store(new_pos_secs.to_bits(), Ordering::Relaxed);

                // 4. Seek flush : signal à CPAL → drain ring + fade-in.
                seek_flush.store(true, Ordering::Release);

                log::debug!("⏩ Seek Phase6 → {:.2}s ({} frames, cursor={})", seek_seconds, new_frames, new_cursor);
                continue; // Ne pas vérifier is_end ce tour-ci
            }

            // Le callback a peut-être déjà enchaîné : il ne reste que le suivi.
            if let Some(done) = crate::core::audio_player::preload::take_promotion() {
                total_duration.store(done.duration_secs.to_bits(), Ordering::Relaxed);
                playing_path = done.path.clone();
                crate::core::network_player::airplay::sender::now_playing(done.path.clone());
                crate::core::audio_player::track_loop::follow(&done.path);
                log::info!("🔗 Enchaînement sans blanc (callback) → {}", done.path.display());
                let _ = app_handle.emit(
                    "track-advanced",
                    done.path.to_string_lossy().to_string(),
                );
                preload_attempted = None;
                // L'ancien tampon est libéré ici, hors du fil audio.
                drop(done.old_samples);
                // Le tampon n'est plus à lui : le décodeur du titre fini s'arrête de lui-même.
                join_decoder(waiting_decoder.take());
                continue;
            }

            let source: u8 = current_source.load(Ordering::Relaxed);
            let mut is_end: bool = false;

            if source == 1 {
                // En mode FullBuffer, on vérifie si le curseur a atteint la fin
                if let Ok(fb) = full_buffer_data.read() {
                    let cursor: usize = full_buffer_cursor.load(Ordering::Relaxed);
                    // Une boucle ramène la lecture à A : le titre ne finit pas.
                    let decoded = fb.is_complete() || waiting_decoder.is_none();
                    is_end = decoded && cursor >= fb.len() && !loops.holds(fb.len() / output_channels.max(1) as usize);
                }
            } else if loops.holds(full_buffer_data.read().map_or(0, |fb| fb.len() / output_channels.max(1) as usize)) {
                // Titre resté sur l'anneau jusqu'au bout : la boucle a besoin du tampon complet.
                let played = current_position_frames.load(Ordering::Relaxed);
                crate::core::audio_player::track_loop::switch_to_buffer(&loop_source, played * output_channels as usize);
            } else {
                // En mode LiveDecode, le décodeur a fini.
                // Court délai pour que CPAL vide les derniers samples du ring buffer
                std::thread::sleep(std::time::Duration::from_millis(100));
                is_end = true;
            }

            // Mise à jour de la position pour le frontend (10x par seconde)
            let frames: usize = current_position_frames.load(Ordering::Relaxed);
            let new_pos: f64 = frames as f64 / output_sample_rate as f64;
            current_position.store(new_pos.to_bits(), Ordering::Relaxed);

            // ─── PROMOTION : enchaînement sans blanc ───
            // Le curseur a atteint la fin du morceau, mais son audio est encore
            // dans le tampon du système (10-40 ms de marge). On remplace le
            // contenu du FullBuffer par la piste préchargée — un déplacement de
            // `Vec`, sans copie — et on remet le curseur à zéro. Données et
            // curseur sont écrits sous le MÊME verrou en écriture, donc le
            // callback (qui lit les deux sous son verrou de lecture) ne peut
            // pas observer d'état intermédiaire.
            if is_end && !is_stopped.load(Ordering::Relaxed) {
                if let Some(next) = crate::core::audio_player::preload::take_ready() {
                    let next_path = next.path.clone();
                    let next_secs = next.duration_secs;

                    if let Ok(mut fb) = full_buffer_data.write() {
                        let finished = std::mem::replace(&mut *fb, next.samples);
                        full_buffer_cursor.store(0, Ordering::Release);
                        drop(fb);
                        drop(finished);
                    }
                    join_decoder(waiting_decoder.take());

                    // Le gain de la nouvelle piste ne prend effet qu'ici,
                    // c'est-à-dire exactement quand ses échantillons sortent.
                    crate::core::audio_player::replay_gain::promote(next.rg);
                    loops.next_track();

                    total_duration.store(next_secs.to_bits(), Ordering::Relaxed);
                    current_position_frames.store(0, Ordering::Relaxed);
                    current_position.store(0.0_f64.to_bits(), Ordering::Relaxed);
                    playing_path = next_path.clone();
                    crate::core::network_player::airplay::sender::now_playing(next_path.clone());
                    crate::core::audio_player::track_loop::follow(&next_path);

                    log::info!("🔗 Enchaînement sans blanc → {}", next_path.display());
                    let _ = app_handle.emit(
                        "track-advanced",
                        next_path.to_string_lossy().to_string(),
                    );

                    // L'annonce vient d'être consommée : le lancement paresseux
                    // en tête de boucle relancera un préchargement dès que le
                    // frontend aura annoncé la piste d'après.
                    preload_attempted = None;
                    continue;
                }
            }

            if is_end && !is_stopped.load(Ordering::Relaxed) {
                log::debug!(
                    "📦 Fin de piste sans enchaînement : source={} prêt={} annoncé={:?} tentative={:?}",
                    source,
                    crate::core::audio_player::preload::is_ready(),
                    crate::core::audio_player::preload::announced_next(),
                    preload_attempted
                );
            }

            if is_end || is_stopped.load(Ordering::Relaxed) {
                // On vide le buffer final
                if let Ok(mut fb) = full_buffer_data.write() {
                    // Sous ce verrou, le callback ne peut plus enchaîner : s'il l'a
                    // fait depuis le constat de fin, on continue, le tour suivant suit.
                    if !is_stopped.load(Ordering::Relaxed)
                        && crate::core::audio_player::preload::promotion_pending()
                    {
                        continue;
                    }
                    // Plus d'enchaînement possible : sinon le callback, voyant le
                    // tampon vide, prendrait une réserve arrivée trop tard.
                    crate::core::audio_player::preload::abort_current_decode();
                    let discarded = fb.close();
                    drop(fb);
                    drop(discarded);
                }
                break;
            }
        }
        // Avant de rabaisser `is_stopped`, qu'il surveille.
        join_decoder(waiting_decoder.take());

        log::debug!("✅ Lecture terminée");

        // ─── Lire l'intention avant de démonter la sortie ───
        //
        // `is_stopped` porte deux sens que rien ne distingue : « l'utilisateur a
        // demandé l'arrêt » et « le fil de rendu doit se terminer ». Les sorties
        // exclusives — WASAPI, ALSA — lèvent le second dans leur `Drop`, pour
        // rendre le périphérique avant que la piste suivante le réclame.
        //
        // Conséquence : après `drop`, le drapeau vaut `true` même sur une fin
        // naturelle, et le test qui garde `playback-ended` plus bas ne passait
        // jamais. La file ne s'enchaînait donc pas en bit-perfect — alors
        // qu'elle s'enchaînait en partagé, où CPAL n'a pas ce `Drop`.
        //
        // On fige donc la vraie intention ici, tant qu'elle est encore lisible.
        let user_stopped = is_stopped.load(Ordering::Relaxed);

        drop(audio_output);
        log::debug!("🧹 Fin de lecture - backend audio libéré");

        // Remise à zéro AVANT de signaler la fin : dès que `is_stream_alive`
        // tombe, `stop()` rend la main et la piste suivante démarre — ces
        // drapeaux sont alors les siens. Après, on écrasait son `is_playing`
        // (une seconde lecture pouvait partir par-dessus) et sa position.
        is_stopped.store(false, Ordering::SeqCst);
        is_playing.store(false, Ordering::SeqCst);
        current_position.store(0.0_f64.to_bits(), Ordering::Relaxed);
        current_position_frames.store(0, Ordering::Relaxed);
        full_buffer_cursor.store(0, Ordering::Relaxed);
        is_stream_alive.store(false, Ordering::SeqCst);
        
        // Le préchargement en vol n'a plus d'objet : on l'annule et on attend
        // sa sortie, pour ne pas laisser un thread décoder dans le vide.
        //
        // L'annonce est gardée dans les deux cas : sur un arrêt, l'interface a
        // souvent déjà annoncé la suite de la NOUVELLE lecture, et ne la renvoie
        // pas (même chemin). L'effacer privait son premier enchaînement de blanc.
        crate::core::audio_player::preload::abort_current_decode();
        if let Some(h) = preload_handle.take() {
            let _ = h.join();
        }

        // Envoyer un signal au frontend. On renvoie le chemin de la piste
        // RÉELLEMENT en cours : après un ou plusieurs enchaînements, ce n'est
        // plus celle par laquelle la lecture a commencé.
        if !user_stopped {
            if let Err(e) = app_handle.emit("playback-ended", playing_path.to_string_lossy().to_string()) {
                log::error!("❌ Erreur d'envoi de l'event Tauri : {}", e);
            }
        }

        Ok(())
    }

    // ============================================================================
    // DSD FILE THREAD — version simplifiée pour lire les .dsf
    // Pipeline : DsdDecoder → DsdToPcmConverter → Resampler → RingBuffer → CPAL
    // Pas de FullBuffer (overkill pour DSD : 80 Mo en RAM pour 4 min stéréo).
    // ============================================================================
    fn play_dsd_file_thread(
        app_handle: AppHandle,
        file_path: PathBuf,
        is_paused: Arc<AtomicBool>,
        is_playing: Arc<AtomicBool>,
        is_stopped: Arc<AtomicBool>,
        is_stream_alive: Arc<AtomicBool>,
        current_position: Arc<AtomicU64>,
        total_duration: Arc<AtomicU64>,
        volume: Arc<AtomicU8>,
        selected_device_name: Option<String>,
        seek_position: Arc<AtomicU64>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        log::debug!("🎵 [DSD] Fichier sélectionné : {:?}", file_path);

        // Morceau distant : son fichier du cache, complet (la préparation l'a attendu entier).
        // `file_path` reste le repère renvoyé à l'interface.
        // Piste CUE : le fichier qui la porte.
        let passage = passage_of(&file_path)?;
        let source = crate::core::subsonic::stream::cached(&file_path)
            .unwrap_or_else(|| crate::core::cue::virtual_path::real_file(&file_path));

        // ─── 1. Open the right container reader (DSF or DFF) → boxed trait object ───
        let ext = source
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        let decoder: Box<dyn DsdContainerReader + Send> = match ext.as_str() {
            "dsf" => Box::new(DsfDecoder::open(&source)?),
            "dff" => Box::new(DffDecoder::open(&source)?),
            other => {
                return Err(format!(
                    "extension {:?} not supported by the DSD pipeline",
                    other
                )
                .into())
            }
        };
        let decoder: Box<dyn DsdContainerReader + Send> = match &passage {
            Some(passage) => Box::new(crate::core::audio_decoder::dsd::dsd_passage::DsdPassage::open(decoder, passage)?),
            None => decoder,
        };

        // Boucle A-B dans le lecteur lui-même ; en profil Minimal, tout est décodé d'avance et
        // c'est le tampon complet qui boucle.
        let minimal = matches!(
            crate::core::audio_player::audio_quality::current_profile(),
            crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal
        ) && decoder.duration_seconds() <= MAX_DSD_PREDECODE;
        let (decoder, dsd_loops): (Box<dyn DsdContainerReader + Send>, Option<Arc<DsdLoopState>>) = if minimal {
            (decoder, None)
        } else {
            let bounds = crate::core::audio_player::track_loop::begin(&file_path, dsd_loop::frame_rate(decoder.sample_rate()));
            let (looped, state) = dsd_loop::LoopedDsd::new(decoder, bounds);
            (Box::new(looped), Some(state))
        };

        let dsd_rate = decoder.sample_rate();
        let channel_count = decoder.channel_count();
        let duration = decoder.duration_seconds();
        total_duration.store(duration.to_bits(), Ordering::Relaxed);

        // ─── Replay Gain (voie DSD→PCM uniquement) ───
        // Rare sur du DSD, mais il FAUT au minimum repartir de zéro : sans ce
        // recalcul, le facteur du morceau PCM précédent resterait appliqué.
        // Le DoP ne passe pas ici (écriture verbatim, aucun gain).
        {
            use crate::core::audio_player::replay_gain;
            let info = crate::core::audio_metadata::extractor::extractor::extract(&source)
                .map(|file| replay_gain::from_custom_tags(&file.tags.custom_tags))
                .unwrap_or_default();
            replay_gain::apply_track(info);
        }

        log::debug!(
            "🎵 [DSD/{}] Source : {} ch, DSD {} Hz, {:.2}s",
            ext.to_uppercase(),
            channel_count,
            dsd_rate,
            duration
        );

        // ─── 2. CPAL output device + config (mêmes choix que Symphonia path) ───
        let host = cpal::default_host();
        #[cfg(target_os = "macos")]
        let selected_device_name = {
            use crate::core::audio_player::output::dop_engine;
            dop_engine::output_to_keep(selected_device_name, dop_engine::engine_device_name())
        };
        let device: cpal::Device = crate::core::audio_player::output::device_lookup::choose(
            &host,
            selected_device_name.as_deref(),
        )?;

        // Le DSD (DoP ou converti) ne passe pas par les moteurs PCM : ils rendent le DAC.
        crate::core::audio_player::output::shared_engine::close();
        #[cfg(target_os = "windows")]
        crate::core::audio_player::output::close_engine();

        // DoP voulu mais refusé : l'interface le dira.
        #[allow(unused_mut)]
        let mut dop_fallback: Option<crate::core::audio_player::pipeline_info::Fallback> = None;

        // ─── Décision DSD natif (DoP) — Windows uniquement ───
        // DoP si : préférence activée + WASAPI exclusive actif + profil non
        // Minimal + le DAC accepte le format porteur (24-bit au rate DSD/16).
        // Sinon on continue sur le chemin DSD2PCM classique.
        #[cfg(target_os = "windows")]
        {
            use crate::core::audio_player::output;
            let profile_dop = crate::core::audio_player::audio_quality::current_profile();
            let is_minimal = matches!(
                profile_dop,
                crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal
            );
            let dop_wanted = output::dop_enabled()
                && matches!(
                    output::current_preference(),
                    output::AudioBackend::WasapiExclusive
                )
                && !is_minimal;

            if let Some(dsd_loops) = dsd_loops.clone().filter(|_| dop_wanted) {
                let carrier = crate::core::audio_decoder::dsd::dop_encoder::dop_carrier_rate(dsd_rate);
                // Nom complet "Nom (Fabricant)" pour cibler le bon DAC en WASAPI.
                let device_full_name = device
                    .description()
                    .ok()
                    .map(|d| {
                        let name = d.name().to_string();
                        match (d.manufacturer(), d.driver()) {
                            (Some(mfr), _) => format!("{} ({})", name, mfr),
                            (_, Some(drv)) => format!("{} ({})", name, drv),
                            _ => name,
                        }
                    })
                    .unwrap_or_else(|| "Périphérique audio".to_string());

                // Source multicanale sur un DAC stéréo : réencodée en DSD stéréo.
                let dop_ch = crate::core::audio_decoder::dsd::dsd_remodulator::dop_channels(channel_count, |ch| {
                    crate::core::audio_player::audio_output_wasapi::dop_format_supported(carrier, ch, Some(device_full_name.clone()))
                });

                if let Some(dop_ch) = dop_ch {
                    log::info!(
                        "🎚️  DSD natif (DoP) activé : {} → porteur {} Hz sur '{}'",
                        crate::helper::audio::dsd_label(dsd_rate),
                        carrier,
                        device_full_name
                    );
                    // Les lecteurs DSF et DFF rendent tous deux des octets LSB-first.
                    let lsb_first = true;
                    let decoder = crate::core::audio_decoder::dsd::dsd_remodulator::dop_source(decoder, dop_ch)?;
                    return Self::run_dsd_dop_thread(
                        app_handle,
                        output::dop_engine::DopTarget::Wasapi { device_name: device_full_name.clone() },
                        "WASAPI DoP",
                        decoder,
                        file_path,
                        lsb_first,
                        dsd_rate,
                        dop_ch,
                        channel_count,
                        carrier,
                        device_full_name,
                        duration,
                        is_paused,
                        is_playing,
                        is_stopped,
                        is_stream_alive,
                        current_position,
                        total_duration,
                        seek_position,
                        dsd_loops,
                    );
                } else {
                    log::warn!(
                        "🎚️  DoP non supporté par le DAC au porteur {} Hz, fallback DSD2PCM",
                        carrier
                    );
                    dop_fallback = Some(crate::core::audio_player::pipeline_info::Fallback::DopRefuse);
                }
            }
        }

        // ─── Décision DSD natif (DoP) — Linux via ALSA hw exclusif ───
        // DoP si : préférence activée + profil non Minimal + le device
        // sélectionné mappe vers un `hw:` ALSA qui accepte S32_LE @ carrier en
        // accès exclusif. Sinon on continue sur le chemin DSD2PCM classique.
        #[cfg(target_os = "linux")]
        {
            use crate::core::audio_player::output;
            let profile_dop = crate::core::audio_player::audio_quality::current_profile();
            let is_minimal = matches!(
                profile_dop,
                crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal
            );
            if let Some(dsd_loops) = dsd_loops.clone().filter(|_| output::dop_enabled() && !is_minimal) {
                let carrier = crate::core::audio_decoder::dsd::dop_encoder::dop_carrier_rate(dsd_rate);
                let device_full_name = device
                    .description()
                    .ok()
                    .map(|d| {
                        let name = d.name().to_string();
                        match (d.manufacturer(), d.driver()) {
                            (Some(mfr), _) => format!("{} ({})", name, mfr),
                            (_, Some(drv)) => format!("{} ({})", name, drv),
                            _ => name,
                        }
                    })
                    .unwrap_or_else(|| "Périphérique audio".to_string());

                // Résoudre le hw: ALSA : le choix EXPLICITE de l'utilisateur
                // (selected_device_name) d'abord — car `device_full_name` peut
                // avoir défauté sur un autre périphérique si le lookup CPAL a
                // échoué (→ résoudrait la mauvaise carte).
                let hw_id = selected_device_name
                    .as_deref()
                    .and_then(output::dop_alsa::resolve_hw_id)
                    .or_else(|| output::dop_alsa::resolve_hw_id(&device_full_name));

                if let Some(hw_id) = hw_id {
                    // Moteur compatible : on l'enchaîne. Sinon on le ferme avant réservation et sonde (`hw:` occupé).
                    let reused_ch = [channel_count, 2]
                        .into_iter()
                        .filter(|c| *c == channel_count || channel_count > 2)
                        .find(|c| output::dop_engine::engine_compatible(carrier, *c as u16, &device_full_name));
                    let reused = reused_ch.is_some();
                    if !reused {
                        output::dop_engine::teardown_engine();
                    }
                    // Réserver la carte via D-Bus AVANT la probe : PipeWire/Pulse
                    // relâche le `hw:` (sinon ouverture exclusive = EBUSY). La
                    // réservation vit avec le moteur (relâchée à sa fermeture).
                    let reservation = if reused {
                        None
                    } else {
                        output::device_reservation::card_index_from_hw_id(&hw_id).and_then(|idx| {
                            match output::device_reservation::DeviceReservation::acquire(&hw_id) {
                                Ok(r) => Some(r),
                                Err(e) => {
                                    log::warn!("🔒 Réservation carte {idx} échouée ({e}) — tentative sans");
                                    None
                                }
                            }
                        })
                    };

                    let dop_ch = reused_ch.or_else(|| crate::core::audio_decoder::dsd::dsd_remodulator::dop_channels(channel_count, |ch| output::dop_alsa::dop_format_supported(&hw_id, carrier, ch)));
                    if let Some(dop_ch) = dop_ch {
                        log::info!(
                            "🎚️  DSD natif (DoP) ALSA activé : {} → porteur {} Hz sur '{}' ({}){}",
                            crate::helper::audio::dsd_label(dsd_rate),
                            carrier,
                            device_full_name,
                            hw_id,
                            if reused { " — moteur réutilisé" } else { "" }
                        );
                        // Les lecteurs DSF et DFF rendent tous deux des octets LSB-first.
                        let lsb_first = true;
                        let decoder = crate::core::audio_decoder::dsd::dsd_remodulator::dop_source(decoder, dop_ch)?;
                        return Self::run_dsd_dop_thread(
                            app_handle,
                            output::dop_engine::DopTarget::Alsa { hw_id, reservation },
                            "ALSA DoP",
                            decoder,
                            file_path,
                            lsb_first,
                            dsd_rate,
                            dop_ch,
                            channel_count,
                            carrier,
                            device_full_name,
                            duration,
                            is_paused,
                            is_playing,
                            is_stopped,
                            is_stream_alive,
                            current_position,
                            total_duration,
                            seek_position,
                            dsd_loops,
                        );
                    } else {
                        log::warn!(
                            "🎚️  DoP ALSA non supporté au porteur {} Hz (device occupé ou format refusé), fallback DSD2PCM",
                            carrier
                        );
                        // `reservation` est droppée ici → PipeWire reprend la carte.
                        dop_fallback = Some(crate::core::audio_player::pipeline_info::Fallback::DopRefuse);
                    }
                } else {
                    // DoP demandé mais aucune carte : à voir dans le journal, pas seulement en debug.
                    log::warn!(
                        "🎚️  DoP : aucune carte ALSA pour '{}' (sortie choisie : {:?}), fallback DSD2PCM",
                        device_full_name,
                        selected_device_name
                    );
                    dop_fallback = Some(crate::core::audio_player::pipeline_info::Fallback::DeviceNotFound);
                }
            }
        }

        // ─── Décision DSD natif (DoP) — macOS via CoreAudio (hog mode) ───
        // DoP si : préférence activée + profil non Minimal + le device
        // sélectionné se résout en AudioDeviceID acceptant le rate porteur.
        // Rappel : CoreAudio n'a AUCUN transport DSD natif, le DoP est donc la
        // seule voie possible sur Mac — et un DAC class-compliant (UAC2) suffit,
        // aucun pilote propriétaire requis. Un DAC UAC1 (≤ 96 kHz) ne déclarera
        // pas le porteur → `dop_format_supported` échoue → fallback DSD2PCM.
        #[cfg(target_os = "macos")]
        {
            use crate::core::audio_player::output;
            let profile_dop = crate::core::audio_player::audio_quality::current_profile();
            let is_minimal = matches!(
                profile_dop,
                crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal
            );
            if let Some(dsd_loops) = dsd_loops.clone().filter(|_| output::dop_enabled() && !is_minimal) {
                let carrier = crate::core::audio_decoder::dsd::dop_encoder::dop_carrier_rate(dsd_rate);
                let device_full_name = device
                    .description()
                    .ok()
                    .map(|d| {
                        let name = d.name().to_string();
                        match (d.manufacturer(), d.driver()) {
                            (Some(mfr), _) => format!("{} ({})", name, mfr),
                            (_, Some(drv)) => format!("{} ({})", name, drv),
                            _ => name,
                        }
                    })
                    .unwrap_or_else(|| "Périphérique audio".to_string());

                // Même ordre de priorité que le DoP ALSA : le choix EXPLICITE de
                // l'utilisateur d'abord, car `device_full_name` peut avoir
                // défauté sur un autre périphérique si le lookup CPAL a échoué.
                let device_id = selected_device_name
                    .as_deref()
                    .and_then(output::dop_coreaudio::resolve_device_id)
                    .or_else(|| output::dop_coreaudio::resolve_device_id(&device_full_name));

                if let Some(device_id) = device_id {
                    // Moteur vivant et compatible : on l'enchaîne (gapless). Sinon on le
                    // ferme avant de sonder le DAC (le hog mode est alors relâché).
                    let reused_ch = [channel_count, 2]
                        .into_iter()
                        .filter(|c| *c == channel_count || channel_count > 2)
                        .find(|c| output::dop_engine::engine_compatible(carrier, *c as u16, &device_full_name));
                    let reused = reused_ch.is_some();
                    if !reused {
                        output::dop_engine::teardown_engine();
                    }
                    let dop_ch = reused_ch.or_else(|| crate::core::audio_decoder::dsd::dsd_remodulator::dop_channels(channel_count, |ch| output::dop_coreaudio::dop_format_supported(device_id, carrier, ch)));
                    if let Some(dop_ch) = dop_ch {
                        log::info!(
                            "🎚️  DSD natif (DoP) CoreAudio activé : {} → porteur {} Hz sur '{}' (device {}){}",
                            crate::helper::audio::dsd_label(dsd_rate),
                            carrier,
                            device_full_name,
                            device_id,
                            if reused { " — moteur réutilisé" } else { "" }
                        );
                        // Les lecteurs DSF et DFF rendent tous deux des octets LSB-first.
                        let lsb_first = true;
                        let decoder = crate::core::audio_decoder::dsd::dsd_remodulator::dop_source(decoder, dop_ch)?;
                        return Self::run_dsd_dop_thread(
                            app_handle,
                            output::dop_engine::DopTarget::CoreAudio { device: device.clone(), device_id },
                            "CoreAudio DoP",
                            decoder,
                            file_path,
                            lsb_first,
                            dsd_rate,
                            dop_ch,
                            channel_count,
                            carrier,
                            device_full_name,
                            duration,
                            is_paused,
                            is_playing,
                            is_stopped,
                            is_stream_alive,
                            current_position,
                            total_duration,
                            seek_position,
                            dsd_loops,
                        );
                    } else {
                        // Le détail du refus (canaux ou rates déclarés) est
                        // logué juste au-dessus par `dop_format_supported`.
                        log::warn!(
                            "🎚️  DoP CoreAudio non supporté au porteur {} Hz, fallback DSD2PCM",
                            carrier
                        );
                        dop_fallback = Some(crate::core::audio_player::pipeline_info::Fallback::DopRefuse);
                    }
                } else {
                    log::debug!(
                        "🎚️  Aucun AudioDeviceID résolu pour '{}', fallback DSD2PCM",
                        device_full_name
                    );
                    dop_fallback = Some(crate::core::audio_player::pipeline_info::Fallback::Unavailable);
                }
            }
        }

        // On ne joue PAS ce DSD en DoP (toggle off, format non supporté, ou
        // Minimal) → fermer un éventuel moteur DoP vivant (le DAC repasse en PCM).
        #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
        crate::core::audio_player::output::dop_engine::teardown_engine();

        // ─── DSD converti, en exclusif (Linux) ───
        // Comme un fichier PCM : avec « Sortie exclusive », le PCM issu du DSD part
        // au `hw:` de la carte, à son débit intermédiaire (ni rééchantillonnage, ni
        // serveur son). Le profil Minimal garde CPAL, comme pour le DoP.
        #[cfg(target_os = "linux")]
        let exclusive_dsd = {
            use crate::core::audio_player::output;
            let profile = crate::core::audio_player::audio_quality::current_profile();
            let minimal = matches!(profile, crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal);
            if !minimal && matches!(output::current_preference(), output::AudioBackend::AlsaExclusive) {
                let output_name = device
                    .description()
                    .ok()
                    .map(|d| d.name().to_string())
                    .unwrap_or_default();
                let names: Vec<&str> = selected_device_name
                    .as_deref()
                    .into_iter()
                    .chain([output_name.as_str()])
                    .collect();
                let rate = profile.dsd_target_rate(dsd_rate);
                match output::probe_dsd_exclusive(&names, rate, channel_count as u16) {
                    Ok((hw_id, negotiation)) => Some((hw_id, negotiation, rate, output_name)),
                    Err(pattern) => {
                        dop_fallback.get_or_insert(pattern);
                        None
                    }
                }
            } else {
                None
            }
        };

        // Partagé : si la carte choisie est encore hors service (délai de grâce
        // d'une lecture exclusive), elle revient à PipeWire avant d'ouvrir le flux.
        #[cfg(target_os = "linux")]
        let device = match (&exclusive_dsd, selected_device_name.as_deref()) {
            (None, Some(name)) => crate::core::audio_player::output::device_lookup::reclaim_if_held(name)
                .unwrap_or(device),
            _ => device,
        };

        let output_config = device.default_output_config()?;
        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut output_sample_rate = output_config.sample_rate();
        #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
        let mut output_channels = output_config.channels();
        #[cfg(target_os = "linux")]
        if let Some((_, _, rate, _)) = &exclusive_dsd {
            output_sample_rate = *rate;
            output_channels = channel_count as u16;
        }

        // Buffer hardware CPAL : gros sur profil contraint pour tolérer les
        // stalls OS scheduling. Cf. raisonnement détaillé dans play_file_thread.
        let dsd_profile_for_cpal = crate::core::audio_player::audio_quality::current_profile();
        let dsd_buffer_size = match dsd_profile_for_cpal {
            crate::core::audio_player::audio_quality::AudioQualityProfile::Minimal => {
                cpal::BufferSize::Fixed((output_sample_rate as f32 * 0.5) as u32)
            }
            crate::core::audio_player::audio_quality::AudioQualityProfile::Low => {
                cpal::BufferSize::Fixed((output_sample_rate as f32 * 0.2) as u32)
            }
            _ => crate::core::audio_player::output::device_lookup::sound_server_period(
                &host,
                output_sample_rate,
            )
            .map_or(cpal::BufferSize::Default, cpal::BufferSize::Fixed),
        };

        let config = cpal::StreamConfig {
            channels: output_channels,
            sample_rate: output_sample_rate,
            buffer_size: dsd_buffer_size,
        };

        log::debug!(
            "🎚️  [DSD] Config sortie: {} Hz × {} ch / Source : DSD {} Hz × {} ch",
            output_sample_rate, output_channels, dsd_rate, channel_count
        );

        // ─── Pipeline info to the frontend (for the player status bar) ───
        // For DSD the intermediate PCM rate is decided by the active profile
        // (44.1k on Low, 88.2k on High/Medium). The resampler is active iff
        // that intermediate rate differs from the device rate.
        let profile_for_pipeline = crate::core::audio_player::audio_quality::current_profile();
        let intermediate_pcm_rate = profile_for_pipeline.dsd_target_rate(dsd_rate);
        // DSD converti : CPAL, ou le `hw:` en exclusif sous Linux (jamais WASAPI ici).
        #[cfg(target_os = "linux")]
        let backend_dsd = if exclusive_dsd.is_some() {
            crate::core::audio_player::output::AudioBackend::AlsaExclusive
        } else {
            crate::core::audio_player::output::AudioBackend::CpalShared
        };
        #[cfg(not(target_os = "linux"))]
        let backend_dsd = crate::core::audio_player::output::AudioBackend::CpalShared;
        let dsd_device_name = device
            .description()
            .ok()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|| "Périphérique audio".to_string());
        crate::core::audio_player::pipeline_info::PlaybackPipelineInfo {
            source_format: crate::helper::audio::dsd_label(dsd_rate),
            source_sample_rate: dsd_rate,
            source_bits: 1,
            source_channels: channel_count as u8,
            intermediate_pcm_rate: Some(intermediate_pcm_rate),
            dsd_filter_taps: Some((profile_for_pipeline.dsd_filter_window_bytes() * 8) as u32),
            dsd_decimation: Some(dsd_rate / intermediate_pcm_rate),
            output_sample_rate,
            output_channels: output_channels as u8,
            device_name: dsd_device_name,
            resampler_active: intermediate_pcm_rate != output_sample_rate,
            quality_profile: format!("{:?}", profile_for_pipeline).to_lowercase(),
            backend: backend_dsd.display_name().to_string(),
            bit_perfect: false,
            fallback: dop_fallback,
        }
        .emit(&app_handle);

        // ─── 3. Ring buffer ───
        // Taille pilotée par le profil :
        //   - Minimal : on dimensionne le buffer pour CONTENIR TOUT LE MORCEAU
        //     (+ 2 s de marge). Le décodeur DSD remplira tout, et CPAL n'aura
        //     plus qu'à drainer en memcpy. Pre-decode complet, garanti sans
        //     underrun même sur VM saturée.
        //   - Autres : taille par durée (1-5s) → pas assez pour pre-decode
        //     mais permet de lancer la lecture rapidement.
        let profile = crate::core::audio_player::audio_quality::current_profile();
        let force_full_decode = dsd_loops.is_none();
        let ring_secs = if force_full_decode {
            (duration as f32) + 2.0
        } else {
            profile.ring_buffer_seconds()
        };
        let ring_capacity = ((output_sample_rate as f32 * ring_secs)
            as usize)
            * output_channels as usize;
        log::debug!(
            "🔁 [DSD] Ring buffer : {:.1}s ({} samples, profile {:?}, full_decode={})",
            ring_secs, ring_capacity, profile, force_full_decode
        );
        let ring_buffer = ringbuf::HeapRb::<f32>::new(ring_capacity);
        let (producer, mut consumer) = ring_buffer.split();

        // ─── 4. Atomics partagées avec la callback CPAL ───
        let current_position_frames = Arc::new(AtomicUsize::new(0));
        let seek_flush = Arc::new(AtomicBool::new(false));

        // ─── 5. Spawn DSD playback thread ───
        let producer_for_thread = producer;
        let is_stopped_dec = is_stopped.clone();
        // Pré-décodage complet : le décodeur lit tout, le départ se place dans le tampon.
        let start_bits = if force_full_decode { seek_position.swap(u64::MAX, Ordering::Relaxed) } else { u64::MAX };
        let seek_position_dec = seek_position.clone();
        let current_position_frames_dec = current_position_frames.clone();
        let total_duration_dec = total_duration.clone();
        let seek_flush_dec = seek_flush.clone();
        let dsd_loops_dec = dsd_loops.clone();

        let decoder_handle = std::thread::spawn(move || {
            run_dsd_playback(
                decoder,
                output_sample_rate,
                output_channels,
                producer_for_thread,
                is_stopped_dec,
                seek_position_dec,
                current_position_frames_dec,
                total_duration_dec,
                seek_flush_dec,
                dsd_loops_dec,
            )
        });

        // ─── 6. Wait for pre-fill (Minimal = pre-decode complet) ───
        // Stratégie selon le profil :
        //   - Minimal : attendre que le thread décodeur ait FINI (pre-decode
        //     complet du fichier dans le ring buffer). Garanti sans underrun.
        //   - Autres  : attendre `pre_fill_ratio` de remplissage (25-40 %) puis
        //     lancer CPAL — démarrage rapide, lecture en streaming.
        if force_full_decode {
            log::info!("⏳ [DSD] Profil Minimal : pré-décodage complet du fichier en RAM...");
            let _ = app_handle.emit("playback-preparing", true);
            let prep_start = std::time::Instant::now();
            // Total = durée × sample rate × ch × 4 octets (f32).
            let total_bytes = (duration
                * output_sample_rate as f64
                * output_channels as f64
                * 4.0) as u64;
            let mut last_emit = std::time::Instant::now();
            while !decoder_handle.is_finished() {
                if is_stopped.load(Ordering::Relaxed) {
                    log::debug!("⏹ Stop pendant pre-decode DSD");
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));

                // Emit progress toutes les 200 ms.
                if last_emit.elapsed().as_millis() >= 200 {
                    last_emit = std::time::Instant::now();
                    let decoded_bytes = consumer.occupied_len() as u64 * 4;
                    let _ = app_handle.emit(
                        "playback-preparing-progress",
                        serde_json::json!({
                            "decoded_bytes": decoded_bytes,
                            "total_bytes": total_bytes,
                        }),
                    );
                }
            }
            log::info!(
                "✅ [DSD] Pré-décodage terminé en {:.2}s",
                prep_start.elapsed().as_secs_f64()
            );

            // ─── 6b. Drain ring buffer → Vec<f32> (FullBuffer mode) ───
            // Le ring buffer contient tout le fichier décodé (consumer.occupied_len()
            // = nombre total de samples f32 stéréo). On le vide dans un Vec<f32>
            // pour que CPAL puisse y lire à n'importe quel index → seek instantané.
            // Sans ça, le ring buffer est FIFO et le seek arrière est impossible.
            let drain_len = consumer.occupied_len();
            let mut drained: Vec<f32> = vec![0.0f32; drain_len];
            let drained_n = consumer.pop_slice(&mut drained);
            drop(consumer); // plus utilisé en mode FullBuffer
            // Si pop_slice a retourné moins que prévu (peu probable, mais
            // possible si stop pendant pre-decode), on tronque pour ne pas
            // jouer des zéros à la fin du buffer.
            drained.truncate(drained_n);
            log::debug!(
                "📦 [DSD-FullBuffer] {} samples drainés ({:.1} Mo), prêt pour seek instantané",
                drained_n,
                drained.len() as f32 * 4.0 / 1024.0 / 1024.0
            );

            let full_buffer: Arc<Vec<f32>> = Arc::new(drained);
            let start_frames = if start_bits == u64::MAX { 0 } else { (f64::from_bits(start_bits) * output_sample_rate as f64) as usize };
            let full_buffer_cursor: Arc<AtomicUsize> = Arc::new(AtomicUsize::new(start_frames * output_channels as usize));
            current_position_frames.store(start_frames, Ordering::Relaxed);

            // Le décodeur a déjà terminé son travail (pre-decode complet). On
            // joint maintenant pour libérer le handle ; il ne fera plus rien.
            match decoder_handle.join() {
                Ok(Ok(_)) => log::debug!("🎵 [DSD-FullBuffer] Décodeur joint OK"),
                Ok(Err(e)) => log::error!("❌ [DSD-FullBuffer] Erreur thread: {}", e),
                Err(_) => log::error!("❌ Panic dans le thread DSD"),
            }

            let _ = app_handle.emit("playback-preparing", false);

            // ─── 7. Build CPAL stream FullBuffer ───
            is_playing.store(true, Ordering::SeqCst);

            let is_paused_cpal = is_paused.clone();
            let is_stopped_cpal = is_stopped.clone();
            let current_position_frames_cpal = current_position_frames.clone();
            let volume_cpal = volume.clone();
            let seek_flush_cpal = seek_flush.clone();
            let full_buffer_cpal = full_buffer.clone();
            let full_buffer_cursor_cpal = full_buffer_cursor.clone();
            let mut fade_in_samples: usize = 0;
            let cpal_error_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let output_channels_cpal = output_channels;
            let loops = crate::core::audio_player::track_loop::begin(&file_path, output_sample_rate);
            loops.set_ended(true);
            let loops_cpal = loops.clone();

            let stream = device.build_output_stream(
                config.clone(),
                move |output: &mut [f32], _| {
                    if is_paused_cpal.load(Ordering::Relaxed)
                        || is_stopped_cpal.load(Ordering::Relaxed)
                    {
                        output.fill(0.0);
                        return;
                    }

                    // Seek flush : reposition du curseur (Phase 8 a déjà écrit
                    // full_buffer_cursor + current_position_frames, ici on
                    // ajoute juste le fade-in et on silence ce callback pour
                    // éviter le click).
                    if seek_flush_cpal.load(Ordering::Acquire) {
                        seek_flush_cpal.store(false, Ordering::Release);
                        loops_cpal.sought();
                        fade_in_samples = 2048;
                        output.fill(0.0);
                        return;
                    }

                    let samples_read = loops_cpal.read(
                        full_buffer_cpal.as_slice(),
                        &full_buffer_cursor_cpal,
                        output,
                        output_channels_cpal as usize,
                    );
                    if samples_read < output.len() {
                        output[samples_read..].fill(0.0);
                    }

                    // Position : dériver depuis le curseur (source de vérité)
                    if samples_read > 0 && !seek_flush_cpal.load(Ordering::Relaxed) {
                        let c = full_buffer_cursor_cpal.load(Ordering::Relaxed);
                        current_position_frames_cpal
                            .store(c / output_channels_cpal as usize, Ordering::Relaxed);
                    }

                    let vol = volume_cpal.load(Ordering::Relaxed) as f32 / 100.0
                        * crate::core::audio_player::replay_gain::current_factor();
                    for s in output.iter_mut() {
                        let fade = if fade_in_samples > 0 {
                            fade_in_samples -= 1;
                            (2048 - fade_in_samples) as f32 / 2048.0
                        } else {
                            1.0
                        };
                        *s = (*s * vol * fade * 0.98).clamp(-1.0, 1.0);
                    }
                },
                {
                    let cpal_error_count = cpal_error_count.clone();
                    move |err| {
                        let n = cpal_error_count.fetch_add(1, Ordering::Relaxed);
                        if n == 0 || (n < 1000 && n % 100 == 0) || n % 1000 == 0 {
                            log::error!("❌ [DSD-FullBuffer] Erreur CPAL (#{}): {:?}", n + 1, err);
                        }
                    }
                },
                None,
            )?;

            stream.play()?;
            log::debug!("▶️ [DSD-FullBuffer] Lecture en cours...");
            let _ = app_handle.emit("playback-preparing", false);

            // ─── 8. Phase 8 — Wait for end + handle seek (Minimal/FullBuffer) ───
            let total_frames_expected = full_buffer.len() / output_channels as usize;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(100));

                // SEEK : maj directe du curseur + flush pour fade-in.
                let seek_bits = seek_position.load(Ordering::Relaxed);
                if seek_bits != u64::MAX {
                    seek_position.store(u64::MAX, Ordering::Relaxed);
                    let total_dur = f64::from_bits(total_duration.load(Ordering::Relaxed));
                    let seek_seconds = seek_target(f64::from_bits(seek_bits), total_dur);
                    let new_frames = (seek_seconds * output_sample_rate as f64) as usize;
                    let new_cursor = new_frames * output_channels as usize;

                    full_buffer_cursor.store(new_cursor, Ordering::Release);
                    current_position_frames.store(new_frames, Ordering::Release);
                    let new_pos_secs = new_frames as f64 / output_sample_rate as f64;
                    current_position.store(new_pos_secs.to_bits(), Ordering::Relaxed);
                    seek_flush.store(true, Ordering::Release);

                    log::debug!(
                        "⏩ [DSD-FullBuffer] Seek → {:.2}s ({} frames, cursor={})",
                        seek_seconds, new_frames, new_cursor
                    );
                    continue;
                }

                let frames = current_position_frames.load(Ordering::Relaxed);
                let new_pos = frames as f64 / output_sample_rate as f64;
                current_position.store(new_pos.to_bits(), Ordering::Relaxed);

                if is_stopped.load(Ordering::Relaxed)
                    || (frames >= total_frames_expected && !loops.holds(total_frames_expected))
                {
                    break;
                }
            }

            log::debug!("✅ [DSD-FullBuffer] Lecture terminée");
            drop(stream);

            let user_stopped = is_stopped.load(Ordering::Relaxed);
            // Remise à zéro avant le signal de fin : voir la fin du chemin PCM.
            is_stopped.store(false, Ordering::SeqCst);
            is_playing.store(false, Ordering::SeqCst);
            current_position.store(0.0_f64.to_bits(), Ordering::Relaxed);
            current_position_frames.store(0, Ordering::Relaxed);
            is_stream_alive.store(false, Ordering::SeqCst);

            if !user_stopped {
                if let Err(e) = app_handle.emit(
                    "playback-ended",
                    file_path.to_string_lossy().to_string(),
                ) {
                    log::error!("❌ Erreur d'envoi de l'event Tauri : {}", e);
                }
            }

            return Ok(());
        } else {
            let pre_fill_threshold = (ring_capacity as f32 * profile.pre_fill_ratio()) as usize;
            log::debug!("⏳ [DSD] Attente du premier bloc audio...");
            let start_wait = std::time::Instant::now();
            loop {
                if consumer.occupied_len() > pre_fill_threshold {
                    log::debug!("✅ [DSD] Premier bloc prêt après {:?}", start_wait.elapsed());
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
                if start_wait.elapsed().as_secs() > 5 {
                    log::debug!("⚠️ [DSD] Timeout attente premier bloc");
                    break;
                }
            }
        }

        is_playing.store(true, Ordering::SeqCst);

        // ─── 7 bis. Sortie exclusive (Linux) : même ring buffer, rendu ALSA ───
        #[cfg(target_os = "linux")]
        if let Some((hw_id, negotiation, rate, output_name)) = exclusive_dsd {
            let atomics = crate::core::audio_player::output::PlaybackAtomics {
                is_paused: is_paused.clone(),
                is_stopped: is_stopped.clone(),
                volume: volume.clone(),
                current_position_frames: current_position_frames.clone(),
            };
            let output = crate::core::audio_player::output::open_dsd_exclusive(
                hw_id,
                output_name,
                negotiation,
                rate,
                output_channels,
                consumer,
                atomics,
                seek_flush.clone(),
            )?;
            log::info!("🎚️  [DSD] Converti en PCM {rate} Hz, sortie ALSA exclusive");
            return Self::finish_dsd_playback(
                output,
                decoder_handle,
                &app_handle,
                &file_path,
                duration,
                output_sample_rate,
                dsd_loops,
                &current_position_frames,
                &current_position,
                &is_stopped,
                &is_paused,
                &is_playing,
                &is_stream_alive,
            );
        }

        // ─── 7. Build CPAL stream (LiveDecode-only) ───
        let is_paused_cpal = is_paused.clone();
        let is_stopped_cpal = is_stopped.clone();
        let current_position_frames_cpal = current_position_frames.clone();
        let volume_cpal = volume.clone();
        // Compteur d'erreurs CPAL (underrun, etc.) pour throttler le log :
        // sur VM/CPU faible, on peut en recevoir des centaines par seconde,
        // c'est inutile de toutes les écrire. On log 1 sur 100.
        let cpal_error_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seek_flush_cpal = seek_flush.clone();
        let mut fade_in_samples: usize = 0;

        let stream = device.build_output_stream(
            config.clone(),
            move |output: &mut [f32], _| {
                if is_paused_cpal.load(Ordering::Relaxed)
                    || is_stopped_cpal.load(Ordering::Relaxed)
                {
                    output.fill(0.0);
                    return;
                }

                if seek_flush_cpal.load(Ordering::Relaxed) {
                    let to_skip = consumer.occupied_len();
                    consumer.skip(to_skip);
                    seek_flush_cpal.store(false, Ordering::Relaxed);
                    fade_in_samples = 2048;
                    output.fill(0.0);
                    return;
                }

                let read = consumer.pop_slice(output);
                // Underrun → silence sur le reste
                for s in output[read..].iter_mut() {
                    *s = 0.0;
                }

                // Position update : LiveDecode = incrément des frames jouées
                if read > 0 {
                    let frames = read / output_channels as usize;
                    current_position_frames_cpal.fetch_add(frames, Ordering::Relaxed);
                }

                // Volume + Replay Gain + fade-in post-seek + clipping de sécurité
                let vol = volume_cpal.load(Ordering::Relaxed) as f32 / 100.0
                    * crate::core::audio_player::replay_gain::current_factor();
                for s in output.iter_mut() {
                    let fade = if fade_in_samples > 0 {
                        fade_in_samples -= 1;
                        (2048 - fade_in_samples) as f32 / 2048.0
                    } else {
                        1.0
                    };
                    *s = (*s * vol * fade * 0.98).clamp(-1.0, 1.0);
                }
            },
            {
                let cpal_error_count = cpal_error_count.clone();
                move |err| {
                    let n = cpal_error_count.fetch_add(1, Ordering::Relaxed);
                    // Log la 1re, puis 1/100, puis 1/1000 pour signaler le
                    // problème sans inonder la console.
                    if n == 0 || (n < 1000 && n % 100 == 0) || n % 1000 == 0 {
                        log::error!("❌ [DSD] Erreur CPAL (#{}): {:?}", n + 1, err);
                    }
                }
            },
            None,
        )?;

        stream.play()?;
        log::debug!("▶️ [DSD] Lecture en cours...");

        Self::finish_dsd_playback(
            stream,
            decoder_handle,
            &app_handle,
            &file_path,
            duration,
            output_sample_rate,
            dsd_loops,
            &current_position_frames,
            &current_position,
            &is_stopped,
            &is_paused,
            &is_playing,
            &is_stream_alive,
        )
    }

    /// Attend la fin du décodage en publiant la position jouée, dix fois par seconde.
    /// Le son part dès le premier bloc, bien avant la fin du décodage : sans ça, la position
    /// restait à 0 puis sautait d'un coup. Rend le décodeur d'un long morceau, encore en vie.
    fn track_decoder(
        handle: JoinHandle<Result<(), String>>,
        full_buffer_data: &RwLock<SampleStore>,
        current_position_frames: &AtomicUsize,
        current_position: &AtomicU64,
        output_sample_rate: u32,
    ) -> Option<JoinHandle<Result<(), String>>> {
        while !handle.is_finished() {
            if full_buffer_data.read().is_ok_and(|fb| fb.is_complete()) {
                return Some(handle);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            let frames = current_position_frames.load(Ordering::Relaxed);
            let position = frames as f64 / output_sample_rate.max(1) as f64;
            current_position.store(position.to_bits(), Ordering::Relaxed);
        }
        join_decoder(Some(handle));
        None
    }

    /// Fin d'une lecture DSD en décodage direct, quelle que soit la sortie (flux
    /// CPAL ou rendu exclusif) : attend la fin du décodage puis celle du rendu,
    /// relâche la sortie, prévient l'interface.
    #[allow(clippy::too_many_arguments)]
    fn finish_dsd_playback<S, E: std::fmt::Display>(
        stream: S,
        decoder_handle: std::thread::JoinHandle<Result<(), E>>,
        app_handle: &AppHandle,
        file_path: &std::path::Path,
        duration: f64,
        output_sample_rate: u32,
        loops: Option<Arc<DsdLoopState>>,
        current_position_frames: &AtomicUsize,
        current_position: &AtomicU64,
        is_stopped: &AtomicBool,
        is_paused: &AtomicBool,
        is_playing: &AtomicBool,
        is_stream_alive: &AtomicBool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Safety : re-émettre preparing: false en cas d'event perdu (cf. path Symphonia).
        let _ = app_handle.emit("playback-preparing", false);

        // ─── 8. Wait for end of decode + drain ring buffer ───
        // Wait for the CPAL callback to drain the ring buffer.
        // We can't peek the consumer from here (it was moved into the closure),
        // so we compare the played frames count against the expected total.
        let total_frames_expected = (duration * output_sample_rate as f64) as usize;
        // Le décodage rend souvent un peu moins que la durée annoncée : sans ce repli,
        // la fin n'arrivait jamais et la file ne passait pas au morceau suivant.
        let mut last_frames = usize::MAX;
        let mut idle_polls = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));

            // Position update pour le frontend
            let frames = match &loops {
                Some(l) => l.settle(current_position_frames, output_sample_rate),
                None => current_position_frames.load(Ordering::Relaxed),
            };
            let new_pos = frames as f64 / output_sample_rate as f64;
            current_position.store(new_pos.to_bits(), Ordering::Relaxed);

            if is_stopped.load(Ordering::Relaxed) {
                break;
            }
            // Le décodeur reste là en fin de fichier : un saut ou une boucle peut le relancer.
            if !decoder_handle.is_finished() && !loops.as_ref().is_some_and(|l| l.ended()) {
                idle_polls = 0;
                last_frames = frames;
                continue;
            }
            if frames >= total_frames_expected {
                break;
            }
            // Tampon vidé : plus rien ne joue depuis 1 s, hors pause.
            if frames == last_frames && !is_paused.load(Ordering::Relaxed) {
                idle_polls += 1;
                if idle_polls >= 10 {
                    log::debug!("✅ [DSD] Fin du tampon ({frames}/{total_frames_expected} trames)");
                    break;
                }
            } else {
                idle_polls = 0;
            }
            last_frames = frames;
        }

        log::debug!("✅ [DSD] Lecture terminée");

        // Le rendu exclusif lève `is_stopped` en se refermant : l'intention se
        // lit avant.
        let user_stopped = is_stopped.load(Ordering::Relaxed);
        if let Some(l) = &loops {
            l.close();
        }
        match decoder_handle.join() {
            Ok(Ok(_)) => log::debug!("🎵 [DSD] Décodage terminé"),
            Ok(Err(e)) => log::error!("❌ [DSD] Erreur thread décodage: {}", e),
            Err(_) => log::error!("❌ [DSD] Panic dans le thread"),
        }
        drop(stream);

        // Remise à zéro avant le signal de fin : voir la fin du chemin PCM.
        is_stopped.store(false, Ordering::SeqCst);
        is_playing.store(false, Ordering::SeqCst);
        current_position.store(0.0_f64.to_bits(), Ordering::Relaxed);
        current_position_frames.store(0, Ordering::Relaxed);
        is_stream_alive.store(false, Ordering::SeqCst);

        if !user_stopped {
            if let Err(e) =
                app_handle.emit("playback-ended", file_path.to_string_lossy().to_string())
            {
                log::error!("❌ Erreur d'envoi de l'event Tauri : {}", e);
            }
        }

        Ok(())
    }

    /// DSD natif (DoP) : trames DoP vers le render persistant de l'OS (`target`), écrites telles quelles au DAC.
    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    #[allow(clippy::too_many_arguments)]
    fn run_dsd_dop_thread(
        app_handle: AppHandle,
        target: crate::core::audio_player::output::dop_engine::DopTarget,
        backend: &'static str,
        decoder: Box<dyn DsdContainerReader + Send>,
        file_path: PathBuf,
        lsb_first: bool,
        dsd_rate: u32,
        channel_count: u8,
        // Canaux de la source : plus que `channel_count` quand elle a été réencodée en stéréo.
        source_channels: u8,
        carrier_rate: u32,
        device_full_name: String,
        duration: f64,
        is_paused: Arc<AtomicBool>,
        is_playing: Arc<AtomicBool>,
        is_stopped: Arc<AtomicBool>,
        is_stream_alive: Arc<AtomicBool>,
        current_position: Arc<AtomicU64>,
        total_duration: Arc<AtomicU64>,
        seek_position: Arc<AtomicU64>,
        loops: Arc<DsdLoopState>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use crate::core::audio_player::output::dop_engine;

        let channels = channel_count as u16;
        let profile = crate::core::audio_player::audio_quality::current_profile();

        // ─── Démarrer la piste sur le MOTEUR DoP persistant (gapless) ───
        // Réutilise le moteur vivant si le DAC est déjà locké sur un carrier
        // compatible (→ démarrage instantané, pas de warm-up). Sinon en crée un
        // nouveau (warm-up ~2.5 s pour le lock DSD).
        let (handle, warmup_needed) = match dop_engine::begin_track_on_engine(
            carrier_rate,
            channels,
            device_full_name.clone(),
            target,
            is_paused.clone(),
            &is_stopped,
            decoder,
            lsb_first,
            seek_position.clone(),
            total_duration.clone(),
            loops.clone(),
        ) {
            Ok(v) => v,
            // Arrêté pendant l'ouverture du DAC : ce n'est pas un échec.
            Err(_) if is_stopped.load(Ordering::SeqCst) => {
                let _ = app_handle.emit("playback-preparing", false);
                is_stopped.store(false, Ordering::SeqCst);
                is_playing.store(false, Ordering::SeqCst);
                current_position.store(0.0_f64.to_bits(), Ordering::Relaxed);
                is_stream_alive.store(false, Ordering::SeqCst);
                return Ok(());
            }
            Err(e) => {
                log::error!("❌ Moteur DoP indisponible: {e}");
                let _ = app_handle.emit("playback-preparing", false);
                is_playing.store(false, Ordering::SeqCst);
                return Err(format!("DoP engine: {e}").into());
            }
        };

        // ─── Pipeline info (DoP) ───
        crate::core::audio_player::pipeline_info::PlaybackPipelineInfo {
            source_format: crate::helper::audio::dsd_label(dsd_rate),
            source_sample_rate: dsd_rate,
            source_bits: 1,
            source_channels,
            // Réencodée : passée par du PCM au seizième du débit DSD, plus bit-perfect.
            intermediate_pcm_rate: (source_channels > channel_count).then_some(dsd_rate / 16),
            dsd_filter_taps: None,
            dsd_decimation: (source_channels > channel_count).then_some(16),
            output_sample_rate: carrier_rate,
            output_channels: channel_count,
            device_name: device_full_name.clone(),
            resampler_active: false,
            quality_profile: format!("{:?}", profile).to_lowercase(),
            backend: backend.to_string(),
            bit_perfect: source_channels == channel_count,
            fallback: None,
        }
        .emit(&app_handle);

        // Compteur figé UNIQUEMENT si un warm-up est nécessaire (nouveau moteur).
        // En réutilisation, le DAC est déjà locké → démarrage instantané.
        if warmup_needed {
            let _ = app_handle.emit("playback-preparing", true);
        } else {
            let _ = app_handle.emit("playback-preparing", false);
        }

        is_playing.store(true, Ordering::SeqCst);
        is_stream_alive.store(true, Ordering::SeqCst);

        // ─── Attente fin de piste : position + dé-figeage compteur ───
        let mut preparing_cleared = !warmup_needed;
        let wait_start = std::time::Instant::now();
        let total_frames_expected = (duration * carrier_rate as f64) as usize;
        let end_threshold = total_frames_expected.saturating_sub(carrier_rate as usize / 4);
        let mut user_stopped = false;
        let mut stalls = dop_engine::StallWatch::new();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(50));

            // Dé-fige le compteur quand la musique démarre (warm-up fini) ou
            // après un garde-fou de 6 s.
            if !preparing_cleared
                && (handle.audio_started.load(Ordering::Relaxed)
                    || wait_start.elapsed().as_secs() >= 6)
            {
                let _ = app_handle.emit("playback-preparing", false);
                preparing_cleared = true;
            }

            let frames = loops.settle(&handle.music_frames_played, carrier_rate);
            let new_pos = frames as f64 / carrier_rate as f64;
            current_position.store(new_pos.to_bits(), Ordering::Relaxed);

            // Réserve vide en pleine piste : le fichier n'arrive pas assez vite.
            let expected = handle.audio_started.load(Ordering::Relaxed)
                && !is_paused.load(Ordering::Relaxed)
                && !handle.decoder_done.load(Ordering::Relaxed);
            if let Some(gap) = stalls.observe(frames, expected, std::time::Instant::now()) {
                let at = new_pos as u64;
                log::warn!(
                    "⚠️  [DoP] {:.1} s de silence à {}:{:02} : le fichier n'arrive pas assez vite du disque",
                    gap.as_secs_f64(),
                    at / 60,
                    at % 60
                );
            }

            if is_stopped.load(Ordering::Relaxed) {
                user_stopped = true;
                break;
            }
            if handle.decoder_done.load(Ordering::Relaxed) && frames >= end_threshold {
                break;
            }
        }

        // Fin de piste : on GARDE le moteur vivant (silence DSD → DAC locké,
        // gapless). Le décodeur courant est arrêté ; un watchdog fermera le
        // moteur si aucune piste ne suit dans 5 s (vrai arrêt utilisateur).
        // Sur STOP utilisateur : on draine la musique bufferisée pour que
        // l'audio se taise IMMÉDIATEMENT (sinon jusqu'à ~20 s de buffer joué).
        dop_engine::end_current_track_on_engine(user_stopped);

        log::debug!("✅ [DoP] Fin de piste (moteur gardé vivant, user_stopped={user_stopped})");
        // Remise à zéro avant le signal de fin : voir la fin du chemin PCM.
        is_stopped.store(false, Ordering::SeqCst);
        is_playing.store(false, Ordering::SeqCst);
        current_position.store(0.0_f64.to_bits(), Ordering::Relaxed);
        is_stream_alive.store(false, Ordering::SeqCst);

        if !preparing_cleared {
            let _ = app_handle.emit("playback-preparing", false);
        }

        // playback-ended seulement sur fin naturelle (→ le frontend enchaîne).
        if !user_stopped {
            if let Err(e) =
                app_handle.emit("playback-ended", file_path.to_string_lossy().to_string())
            {
                log::error!("❌ Erreur d'envoi de l'event Tauri : {}", e);
            }
        }

        Ok(())
    }
}

/// Ce qu'il faut découper pour une piste CUE ; `None` pour un fichier ordinaire.
fn passage_of(path: &std::path::Path) -> Result<Option<crate::core::cue::passage::Passage>, &'static str> {
    let passage = crate::core::cue::passage::of(path);
    if passage.is_none() && crate::core::cue::virtual_path::is_virtual_path(path) {
        return Err(ErrorCode::CueTrackNotPlayable.legacy());
    }
    Ok(passage)
}

fn join_decoder(handle: Option<JoinHandle<Result<(), String>>>) {
    match handle.map(JoinHandle::join) {
        None => {}
        Some(Ok(Ok(()))) => log::debug!("🎵 Décodage terminé"),
        Some(Ok(Err(e))) => log::error!("❌ Erreur thread décodage: {e}"),
        Some(Err(_)) => log::error!("❌ Panic dans le thread de décodage"),
    }
}

/// Le décodeur d'une lecture, reconnu par le tampon où il écrit.
fn next_store_owner() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Mémoire d'un morceau, en échantillons : un quart d'heure est gardé entier quel que soit le format.
fn store_window(seconds: f64, rate: u32, channels: u16) -> usize {
    let whole = (seconds * 1.02 * f64::from(rate) * f64::from(channels)) as usize + 2 * PAGE;
    if seconds > 0.0 && seconds <= 900.0 { whole.max(MAX_SAMPLES) } else { MAX_SAMPLES }
}

/// Cible d'un saut : jamais au-delà de la durée, sauf quand elle est inconnue.
pub fn seek_target(seconds: f64, duration: f64) -> f64 {
    let seconds = seconds.max(0.0);
    if duration > 0.0 { seconds.min(duration) } else { seconds }
}

/// La fin retenue par le rééchantillonneur : sans elle, le morceau est écourté.
fn flush_resampler_tail<P: Producer<Item = f32>>(
    resampler: &mut Option<Resampler>,
    channels: usize,
    output_channels: u16,
    full_buffer_data: &RwLock<SampleStore>,
    current_source: &AtomicU8,
    producer: &mut P,
    is_stopped: &AtomicBool,
) {
    let Some(rs) = resampler.as_mut() else { return };
    let tail = rs.finish();
    if tail.is_empty() {
        return;
    }
    let adapted: Vec<f32> = if channels as u16 != output_channels {
        let mut out: Vec<f32> = vec![0.0f32; (tail.len() / channels) * output_channels as usize];
        adapt_channels(&tail, channels, &mut out, output_channels.into());
        out
    } else {
        tail
    };

    full_buffer_data
        .write()
        .unwrap_or_else(|e| e.into_inner())
        .extend_from_slice(&adapted);

    // Encore en LiveDecode (piste très courte) : l'anneau aussi.
    if current_source.load(Ordering::Relaxed) == 0 {
        let mut offset: usize = 0;
        while offset < adapted.len() && !is_stopped.load(Ordering::Relaxed) && current_source.load(Ordering::Relaxed) == 0 {
            let written: usize = producer.push_slice(&adapted[offset..]);
            offset += written;
            if written == 0 {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
    }
}

// ===============
// DECODER THREAD
// ===============

/// Au-delà, un DSD du profil Minimal se décode au fil de l'eau : entier, il remplirait la mémoire.
const MAX_DSD_PREDECODE: f64 = 1800.0;

/// Plus gros fichier lu d'un coup en mémoire.
const PRELOAD_BYTES: u64 = 512 * 1024 * 1024;

/// Erreurs de lecture d'affilée tolérées avant d'arrêter le morceau.
const READ_RETRIES: u32 = 5;

/// Fichier coupé près de sa fin (5 % de la durée annoncée, au moins 2 s) : une source abîmée
/// dont on a lu l'essentiel, pas une panne de lecture au milieu du morceau.
fn ends_near_declared_duration(at: f64, total: f64) -> bool {
    total > 0.0 && at < total && total - at <= (total * 0.05).max(2.0)
}

/// L'unité de temps du conteneur : souvent l'échantillon, mais pas pour tous les MP4.
#[derive(Clone, Copy)]
struct Clock(TimeBase);

impl Clock {
    fn of(format: &dyn FormatReader, track_id: u32, rate: u32) -> Self {
        let declared = format.tracks().iter().find(|t| t.id == track_id).and_then(|t| t.time_base);
        let sample = NonZero::new(rate).map_or(TimeBase::from_recip(NonZero::<u32>::MIN), TimeBase::from_recip);
        Self(declared.unwrap_or(sample))
    }

    fn samples(self, ticks: i64, rate: u32) -> i64 {
        crate::core::audio_player::passage::convert(ticks, self.0, rate)
    }

    fn ticks(self, seconds: f64) -> i64 {
        (seconds * f64::from(self.0.denom.get()) / f64::from(self.0.numer.get())) as i64
    }
}

/// Durée d'après ce qui est décodé. `whole` : morceau entier, la fin trouvée fait foi ; sinon elle ne
/// fait que repousser une durée absente ou trop courte.
fn correct_duration(total_duration: &AtomicU64, decoded: f64, whole: bool) {
    let total = f64::from_bits(total_duration.load(Ordering::Relaxed));
    if decoded > total + 1.0 || (whole && (decoded - total).abs() > 1.0) {
        total_duration.store(decoded.to_bits(), Ordering::Relaxed);
    }
}

/// Fenêtre pleine : rend ce qui est loin derrière la lecture. Un quart de la fenêtre reste derrière,
/// davantage pour garder A d'une boucle ; un quart au moins reste devant. Faux : rien à rendre.
fn slide_window(full_buffer_data: &RwLock<SampleStore>, loops: &TrackLoop, playing: usize, window: usize, out_ch: usize, start: &mut usize) -> bool {
    let mut keep = playing.saturating_sub(window / 4);
    if let Some(a) = loops.keep_from(playing / out_ch) {
        keep = keep.min(a * out_ch).max(playing.saturating_sub(window / 4 * 3));
    }
    let mut fb = full_buffer_data.write().unwrap_or_else(|e| e.into_inner());
    let freed = fb.release_before(keep);
    *start = fb.start();
    loops.set_hole(0, start.div_ceil(out_ch));
    freed
}

/// Place le format à `ts` ; rend l'échantillon atteint.
fn seek_source(format: &mut dyn FormatReader, track_id: u32, ts: Timestamp) -> Option<u64> {
    let to = symphonia::core::formats::SeekTo::Timestamp { ts, track_id };
    match format.seek(symphonia::core::formats::SeekMode::Accurate, to) {
        Ok(seeked) => Some(seeked.actual_ts.get().max(0) as u64),
        Err(e) => {
            log::warn!("Saut dans le fichier impossible : {e:?}");
            None
        }
    }
}

/// Reprend le fichier juste avant `ts` (un dixième de seconde : certains codecs s'appuient sur
/// les paquets d'avant).
fn resume_rest(
    format: &mut dyn FormatReader,
    decoder: &mut dyn AudioDecoder,
    resampler: &mut Option<Resampler>,
    track_id: u32,
    ts: Timestamp,
    clock: Clock,
) -> bool {
    decoder.reset();
    if let Some(rs) = resampler.as_mut() {
        rs.reset();
    }
    seek_source(format, track_id, Timestamp::from((ts.get() - clock.ticks(0.1)).max(0))).is_some()
}

/// Cale un paquet commençant à `pts` sur `ts` : coupe ce qui précède, remplit ce qui manque.
/// Faux si tout le paquet est avant.
fn align_to(samples: &mut Vec<f32>, channels: usize, pts: i64, ts: i64) -> bool {
    if pts >= ts {
        let missing = ((pts - ts) as usize).min(48_000) * channels;
        samples.splice(..0, std::iter::repeat_n(0.0, missing));
        return true;
    }
    let early = (ts - pts) as usize * channels;
    if early >= samples.len() {
        return false;
    }
    samples.drain(..early);
    true
}

pub fn decode_thread<P>(
    mut format: Box<dyn FormatReader>,
    codec_params: AudioCodecParameters,
    track_id: u32,
    source_sample_rate: u32,
    output_sample_rate: u32,
    channels: usize,
    output_channels: u16,
    mut producer: P,
    full_buffer_data: Arc<RwLock<SampleStore>>,
    is_full_buffer_ready: Arc<AtomicBool>,
    current_source: Arc<AtomicU8>,
    current_position_frames: Arc<AtomicUsize>,
    full_buffer_cursor: Arc<AtomicUsize>,
    is_stopped: Arc<AtomicBool>,
    seek_position: Arc<AtomicU64>,
    sample_rate_for_seek: u32,
    seek_flush: Arc<AtomicBool>,
    total_duration: Arc<AtomicU64>,
    // Fichier encore en téléchargement : combler le début peut être lent.
    arriving: bool,
    // Radio : flux sans fin, rien n'est gardé une fois joué (le différé est en amont, compressé).
    live: bool,
    // Piste CUE : les paquets du bord sont coupés à l'échantillon près.
    passage: bool,
    loops: Arc<TrackLoop>,
    // Mémoire du morceau décodé, en échantillons : au-delà, une fenêtre suit la lecture.
    window: usize,
) -> Result<(), String>
where
    P: Producer<Item = f32>
{
    log::debug!("🧵 Decoder thread démarré");
    let owner = full_buffer_data.read().map(|fb| fb.owner()).unwrap_or(0);
    let clock = Clock::of(&*format, track_id, sample_rate_for_seek);

    let mut decoder: Box<dyn AudioDecoder> = crate::core::audio_player::codecs::codec_registry()
        .make_audio_decoder(&codec_params, &AudioDecoderOptions::default())
        .map_err(|e| format!("decoder creation failed: {:?}", e))?;

    // resampler si besoin (None = aucun resampling, output rate == source rate)
    // Sa qualité (chunk size + sub-chunks) suit le profil audio global.
    let mut resampler: Option<Resampler> = Resampler::maybe_new_with_profile(
        source_sample_rate,
        output_sample_rate,
        channels,
        crate::core::audio_player::audio_quality::current_profile(),
    )?;

    let mut total_frames_decoded: u64 = 0;
    let mut packet_count: u64 = 0;

    // Un saut au-delà du décodé relance le décodage à la cible : le tampon garde
    // ses indices absolus, le début [0, hole_end) reste à zéro et se décode à la
    // fin du fichier (`fill_pos` = prochain échantillon à écrire).
    let out_ch = output_channels as usize;
    let near = output_sample_rate as usize * out_ch;
    let declared = (f64::from_bits(total_duration.load(Ordering::Relaxed)).max(0.0) * near as f64) as usize;
    // Long morceau (#132) : seule une fenêtre est gardée, et le décodeur reste là pour les sauts.
    let mut long = !live && declared > window;
    let mut at_end = false;
    // Décodé d'un trait depuis le début : la fin trouvée est alors la vraie durée.
    let mut from_start = true;
    let mut hole_end: usize = 0;
    let mut fill_pos: Option<usize> = None;
    let mut deferred_seek: Option<usize> = None;
    let mut tail_flushed = false;
    // Erreur de lecture passagère (disque qui se réveille, fichier synchronisé) : on reprend à
    // la fin du dernier paquet lu. Sans ça, le morceau s'arrêtait net et le suivant partait.
    let mut resume_ts: Option<Timestamp> = None;
    let mut read_retries: u32 = 0;
    // Saut précis : le format repart d'un peu avant, ces images-là sont déjà jouées.
    let mut skip_frames: u64 = 0;
    // Boucle A-B : début comblé avant la fin du fichier, qui reste à décoder depuis ici.
    let mut rest_ts: Option<Timestamp> = None;
    // Reprise de cette suite : ce qui précède est jeté, ce qui manque est rempli.
    let mut align_ts: Option<Timestamp> = None;

    loop {
        if is_stopped.load(Ordering::Relaxed) {
            log::debug!("Stop détecté — on quitte le décodage");
            break;
        }

        let (decoded, held, owned) = full_buffer_data.read().map(|fb| (fb.len(), fb.held(), fb.owner() == owner)).unwrap_or((0, 0, false));
        if !owned {
            log::debug!("Tampon passé au titre suivant : décodeur arrêté");
            return Ok(());
        }
        long |= decoded > window;
        if long {
            // Boucle A-B plus longue que la fenêtre : A n'est plus là, le décodeur y retourne.
            if let Some(a) = loops.missed_return() {
                let back = (a as f64 + 0.5) / output_sample_rate as f64;
                let _ = seek_position.compare_exchange(u64::MAX, back.to_bits(), Ordering::Relaxed, Ordering::Relaxed);
            }
            if seek_position.load(Ordering::Relaxed) == u64::MAX {
                let playing = full_buffer_cursor.load(Ordering::Relaxed).min(current_position_frames.load(Ordering::Relaxed) * out_ch);
                let full = held + PAGE > window;
                if at_end || (full && !slide_window(&full_buffer_data, &loops, playing, window, out_ch, &mut hole_end)) {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    continue;
                }
            }
        }

        // ─── Boucle A-B dont le début n'est pas décodé (saut lointain) ───
        if !long && hole_end > 0 && seek_position.load(Ordering::Relaxed) == u64::MAX {
            let cursor = full_buffer_cursor.load(Ordering::Relaxed);
            let wanted = loops.needs_start(cursor / out_ch, hole_end / out_ch, decoded / out_ch);
            if wanted && fill_pos.is_none() && align_ts.is_none() && !tail_flushed && resume_ts.is_some() {
                flush_resampler_tail(&mut resampler, channels, output_channels, &full_buffer_data, &current_source, &mut producer, &is_stopped);
                if let Some(rs) = resampler.as_mut() {
                    rs.reset();
                }
                match seek_source(&mut *format, track_id, Timestamp::ZERO) {
                    Some(at) => {
                        rest_ts = resume_ts;
                        decoder.reset();
                        skip_frames = 0;
                        let start = clock.samples(at as i64, output_sample_rate) as usize * out_ch;
                        fill_pos = Some(start);
                        loops.set_hole(start / out_ch, hole_end / out_ch);
                        log::debug!("Boucle A-B : début du morceau décodé avant la suite");
                    }
                    // Le format est resté où il était : le décodage continue.
                    None => tail_flushed = true,
                }
            } else if !wanted && fill_pos.is_some() && deferred_seek.is_none() {
                // Plus de boucle, ou lecture partie après B : la suite d'abord.
                if let Some(ts) = rest_ts.take() {
                    fill_pos = None;
                    loops.set_hole(0, hole_end / out_ch);
                    if !resume_rest(&mut *format, &mut *decoder, &mut resampler, track_id, ts, clock) {
                        break;
                    }
                    align_ts = Some(ts);
                    skip_frames = 0;
                }
            }
        }

        // ─── SEEK : vérifier si un seek a été demandé ───
        let seek_bits = seek_position.load(Ordering::Relaxed);
        if seek_bits != u64::MAX {
            seek_position.store(u64::MAX, Ordering::Relaxed);

            let total_dur = f64::from_bits(total_duration.load(Ordering::Relaxed));
            let seek_seconds = seek_target(f64::from_bits(seek_bits), total_dur);
            let new_frames = (seek_seconds * output_sample_rate as f64) as usize;

            let target = new_frames * out_ch;
            let decoded_end = decoded;

            // Début en cours de décodage : tout ce qui suit est déjà là.
            let mut restart_fill = false;
            if let Some(pos) = fill_pos {
                // Fichier qui arrive : le comblement suit le téléchargement, attendre une cible
                // lointaine ferait de longues secondes de silence. On repart de la cible.
                let far = arriving && target > pos + 5 * near;
                let in_fill = target >= pos && target < hole_end;
                if in_fill && !far {
                    deferred_seek = Some(new_frames);
                    log::debug!("Seek à {:.1}s différé : début du morceau en cours de décodage", seek_seconds);
                    continue;
                } else if !in_fill && (rest_ts.is_none() || target <= decoded_end) {
                    deferred_seek = None;
                    current_position_frames.store(new_frames, Ordering::Relaxed);
                    seek_flush.store(true, Ordering::Relaxed);
                    log::debug!("Seek FullBuffer à {:.1}s (instantané)", seek_seconds);
                    continue;
                }
                // Comblement abandonné seulement si le saut réussit.
                restart_fill = true;
                log::debug!("Seek à {:.1}s loin du comblement : décodage relancé à la cible", seek_seconds);
            }

            // Déjà décodé, ou atteint dans la seconde : la sortie repositionne
            // son curseur depuis `current_position_frames` au prochain callback.
            if is_full_buffer_ready.load(Ordering::Relaxed)
                && target >= hole_end
                && target <= decoded_end + near
            {
                current_position_frames.store(new_frames, Ordering::Relaxed);
                seek_flush.store(true, Ordering::Relaxed);
                log::debug!("Seek FullBuffer à {:.1}s (instantané)", seek_seconds);
                continue;
            }

            // Plus loin : attendre le décodeur coûterait plusieurs secondes de
            // silence (reprise au démarrage, saut juste après le lancement).
            let seek_ts = clock.ticks(seek_seconds);
            let mut seek_near = |ts: i64| {
                let to = symphonia::core::formats::SeekTo::Timestamp { ts: Timestamp::from(ts.max(0)), track_id };
                format.seek(symphonia::core::formats::SeekMode::Coarse, to)
            };
            // Tout au bout, aucun paquet ne suit la cible : on vise une seconde plus tôt.
            match seek_near(seek_ts).or_else(|_| seek_near(seek_ts - clock.ticks(1.0))) {
                Ok(seeked) => {
                    skip_frames = 0;
                    if restart_fill {
                        fill_pos = None;
                        deferred_seek = None;
                        rest_ts = None;
                    }
                    (tail_flushed, at_end, from_start) = (false, false, false);
                    align_ts = None;
                    decoder.reset();
                    if let Some(ref mut rs) = resampler {
                        rs.reset();
                    }
                    let actual_ts = seeked.actual_ts.get().max(0);
                    let actual_secs = clock.samples(actual_ts, source_sample_rate) as f64 / source_sample_rate as f64;
                    let start_frames = clock.samples(actual_ts, output_sample_rate) as usize;
                    let play_frames = new_frames.max(start_frames);
                    total_frames_decoded = (actual_secs * source_sample_rate as f64) as u64;

                    let discarded = {
                        let mut fb = full_buffer_data.write().unwrap_or_else(|e| e.into_inner());
                        if fb.owner() != owner {
                            // Titre enchaîné entre-temps : le saut est pour lui.
                            let _ = seek_position.compare_exchange(u64::MAX, seek_bits, Ordering::Relaxed, Ordering::Relaxed);
                            return Ok(());
                        }
                        let discarded = fb.restart(start_frames * out_ch);
                        hole_end = fb.start();
                        loops.set_ended(false);
                        loops.set_hole(0, start_frames);
                        full_buffer_cursor.store(play_frames * out_ch, Ordering::Release);
                        current_position_frames.store(play_frames, Ordering::Relaxed);
                        is_full_buffer_ready.store(true, Ordering::Relaxed);
                        current_source.store(1, Ordering::Release);
                        discarded
                    };
                    drop(discarded);

                    // Vide l'anneau et applique le fondu ; on attend l'accusé
                    // (un cycle de callback) avec un plafond de 80 ms.
                    seek_flush.store(true, Ordering::Release);
                    let flush_start = std::time::Instant::now();
                    while seek_flush.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                        if flush_start.elapsed().as_millis() > 80 {
                            seek_flush.store(false, Ordering::Relaxed);
                            break;
                        }
                    }

                    log::debug!(
                        "Seek à {:.1}s hors du décodé : décodage relancé à {:.2}s, début comblé en fin de fichier",
                        seek_seconds,
                        actual_secs
                    );
                }
                Err(e) => {
                    log::error!("Seek échoué: {:?}", e);
                    // Le format a pu bouger avant d'échouer : la lecture reprend là où elle en était.
                    if let Some(ts) = resume_ts.filter(|_| fill_pos.is_none() && !at_end) {
                        flush_resampler_tail(&mut resampler, channels, output_channels, &full_buffer_data, &current_source, &mut producer, &is_stopped);
                        if resume_rest(&mut *format, &mut *decoder, &mut resampler, track_id, ts, clock) {
                            (align_ts, skip_frames) = (Some(ts), 0);
                        }
                    }
                }
            }
            continue;
        }

        // On récupère les paquets (0.6 : Ok(None) = fin de média propre,
        // un UnexpectedEof est désormais toujours une vraie erreur)
        let packet: symphonia::core::packet::Packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => {
                if fill_pos.is_some() {
                    log::warn!("Fin du fichier avant la fin du début à combler");
                    break;
                }
                log::debug!("Fin du fichier - {} packets décodés", packet_count);
                let at = total_frames_decoded as f64 / source_sample_rate as f64;
                let total = f64::from_bits(total_duration.load(Ordering::Relaxed));
                if from_start && !live && total > 0.0 && at + 2.0 < total {
                    log::warn!("⚠️ Fin du fichier à {at:.1}s, le morceau en annonce {total:.1}s");
                }
                if !is_stopped.load(Ordering::Relaxed) && seek_position.load(Ordering::Relaxed) == u64::MAX {
                    flush_resampler_tail(
                        &mut resampler,
                        channels,
                        output_channels,
                        &full_buffer_data,
                        &current_source,
                        &mut producer,
                        &is_stopped,
                    );
                }
                tail_flushed = true;
                loops.set_ended(true);
                if !live {
                    let mut fb = full_buffer_data.write().unwrap_or_else(|e| e.into_inner());
                    correct_duration(&total_duration, fb.len() as f64 / near as f64, from_start);
                    fb.set_complete(long);
                }
                if long {
                    at_end = true;
                    continue;
                }
                if hole_end == 0 {
                    break;
                }
                match format.seek(
                    symphonia::core::formats::SeekMode::Accurate,
                    symphonia::core::formats::SeekTo::Timestamp { ts: Timestamp::ZERO, track_id },
                ) {
                    Ok(seeked) => {
                        if let Some(ref mut rs) = resampler {
                            rs.reset();
                        }
                        let start_ts = seeked.actual_ts.get().max(0) as u64;
                        fill_pos = Some(clock.samples(start_ts as i64, output_sample_rate) as usize * out_ch);
                        log::debug!("Décodage du début du morceau ({:.1}s)", hole_end as f64 / near as f64);
                        continue;
                    }
                    Err(e) => {
                        log::warn!("Début du morceau non décodé : {:?}", e);
                        break;
                    }
                }
            }
            Err(e) => {
                let at = total_frames_decoded as f64 / source_sample_rate as f64;
                let eof = matches!(&e, Error::IoError(io) if io.kind() == std::io::ErrorKind::UnexpectedEof);
                if !live && !eof && read_retries < READ_RETRIES {
                    read_retries += 1;
                    log::warn!("⚠️ Lecture interrompue à {at:.1}s ({e:?}) : essai {read_retries}/{READ_RETRIES}");
                    std::thread::sleep(std::time::Duration::from_millis(100 * read_retries as u64));
                    if let Some(ts) = resume_ts {
                        match format.seek(
                            symphonia::core::formats::SeekMode::Accurate,
                            symphonia::core::formats::SeekTo::Timestamp { ts, track_id },
                        ) {
                            Ok(seeked) => {
                                decoder.reset();
                                skip_frames = clock.samples(seeked.required_ts.get().saturating_sub(seeked.actual_ts.get()).max(0), source_sample_rate) as u64;
                            }
                            Err(se) => log::warn!("Reprise à {at:.1}s impossible : {se:?}"),
                        }
                    }
                    continue;
                }
                let total = f64::from_bits(total_duration.load(Ordering::Relaxed));
                if !live && (long || hole_end == 0) && ends_near_declared_duration(at, total) {
                    log::warn!("⚠️ Fichier incomplet : fin à {at:.1}s sur {total:.1}s annoncées, le morceau s'arrête là ({e:?})");
                    total_duration.store(at.to_bits(), Ordering::Relaxed);
                    if !is_stopped.load(Ordering::Relaxed) && seek_position.load(Ordering::Relaxed) == u64::MAX {
                        flush_resampler_tail(
                            &mut resampler,
                            channels,
                            output_channels,
                            &full_buffer_data,
                            &current_source,
                            &mut producer,
                            &is_stopped,
                        );
                    }
                    tail_flushed = true;
                } else {
                    log::error!("❌ Lecture arrêtée à {at:.1}s sur {total:.1}s : {e:?}");
                }
                if long {
                    // Le morceau s'arrête là, mais un saut en arrière reste possible.
                    at_end = true;
                    loops.set_ended(true);
                    full_buffer_data.write().unwrap_or_else(|e| e.into_inner()).set_complete(true);
                    continue;
                }
                break;
            }
        };

        packet_count += 1;

        if packet.track_id != track_id {
            continue;
        }
        read_retries = 0;
        resume_ts = packet.pts.checked_add(packet.dur);

        let audio_buf: GenericAudioBufferRef<'_> = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(Error::DecodeError(msg)) => {
                if msg.contains("invalid main_data offset") || msg.contains("frame length") {
                    continue;
                }
                log::error!("❌ Erreur décodage grave: {}", msg);
                continue;
            }
            Err(Error::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(e) => {
                let at = total_frames_decoded as f64 / source_sample_rate as f64;
                log::error!("❌ Décodage arrêté à {at:.1}s : {e:?}");
                break;
            }
        };

        let mut samples: Vec<f32> = convert_audio_buffer_to_interleaved(&audio_buf, channels);
        if passage {
            crate::core::audio_player::passage::cut(&mut samples, channels, &packet);
        }
        if skip_frames > 0 {
            let n = (skip_frames as usize).min(samples.len() / channels);
            samples.drain(..n * channels);
            skip_frames -= n as u64;
        }
        if let Some(ts) = align_ts {
            if !align_to(&mut samples, channels, clock.samples(packet.pts.get(), source_sample_rate), clock.samples(ts.get(), source_sample_rate)) {
                continue;
            }
            align_ts = None;
        }

        if samples.is_empty() {
            continue;
        }

        total_frames_decoded += (samples.len() / channels) as u64;

        // RESAMPLING (déléguée au wrapper Resampler ; None = pas de resampling nécessaire)
        let final_samples: Vec<f32> = match resampler.as_mut() {
            Some(rs) => rs.process_interleaved(&samples),
            None => samples,
        };

        // ADAPTATION CANAUX
        let adapted_samples: Vec<f32> = if channels as u16 != output_channels {
            let mut out: Vec<f32> = vec![0.0f32; (final_samples.len() / channels) * output_channels as usize];
            adapt_channels(&final_samples, channels, &mut out, output_channels.into());
            out
        } else {
            final_samples
        };

        // ==== 1. FULL BUFFER WRITER (Nouveau) ====
        if let Some(pos) = fill_pos {
            let end = (pos + adapted_samples.len()).min(hole_end);
            if end > pos {
                let mut fb = full_buffer_data.write().unwrap_or_else(|e| e.into_inner());
                fb.write(pos, &adapted_samples[..end - pos]);
            }
            let done = end >= hole_end;
            if let Some(frames) = deferred_seek {
                if done || frames * out_ch + near / 4 <= end {
                    deferred_seek = None;
                    current_position_frames.store(frames, Ordering::Relaxed);
                    seek_flush.store(true, Ordering::Relaxed);
                }
            }
            loops.set_hole(end / out_ch, hole_end / out_ch);
            if done {
                full_buffer_data.write().unwrap_or_else(|e| e.into_inner()).set_start(0);
                // La suite du fichier attendait le début de la boucle.
                if let Some(ts) = rest_ts.take() {
                    (fill_pos, hole_end) = (None, 0);
                    if resume_rest(&mut *format, &mut *decoder, &mut resampler, track_id, ts, clock) {
                        align_ts = Some(ts);
                        continue;
                    }
                }
                log::debug!("Début du morceau décodé : tampon complet");
                break;
            }
            fill_pos = Some(end);
            continue;
        }
        // Radio : pas de FullBuffer, seul l'anneau de la sortie (plus bas).
        if !live {
            // On récupère le lock en écriture (ça va très vite, CPAL ne fait que lire)
            let mut fb = full_buffer_data.write().unwrap_or_else(|e| e.into_inner());
            if fb.owner() != owner {
                return Ok(());
            }
            fb.extend_from_slice(&adapted_samples);
            // Durée absente ou trop courte : elle suit ce qui est décodé (un téléchargement a la sienne).
            if !arriving {
                correct_duration(&total_duration, fb.len() as f64 / near as f64, false);
            }

            if !is_full_buffer_ready.load(Ordering::Relaxed) {
                // Un quart de seconde d'avance : 2000 échantillons ne faisaient que 5 ms en
                // 192 kHz stéréo, au moindre retard du décodeur la sortie tombait à sec.
                let safety_margin = near / 4;

                // On calcule le nombre de samples déjà joués grâce à l'AtomicUsize
                let played_frames: usize = current_position_frames.load(Ordering::Relaxed);
                let played_samples: usize = played_frames * output_channels as usize;

                if fb.len() > played_samples + safety_margin {
                    // Le FullBuffer reprend là où en est la lecture. Tant qu'on
                    // lit le ring buffer, le curseur ne bouge pas : resté à 0, il
                    // faisait repartir le morceau du début dès que la bascule
                    // arrivait après les premiers échantillons. C'est le cas avec
                    // le serveur son (CPAL PulseAudio), qui préremplit près d'une
                    // seconde d'un coup avant que le décodeur passe devant.
                    // Curseur d'abord : la sortie ne lit la source 1 qu'après.
                    full_buffer_cursor.store(played_samples, Ordering::Release);
                    is_full_buffer_ready.store(true, Ordering::Relaxed);

                    // On bascule sur le FullBuffer (1 = FullBuffer)
                    current_source.store(1, Ordering::Release);

                    log::debug!(
                        "🚀 FullBuffer prêt ! ({} samples) - Basculement effectué",
                        fb.len()
                    );
                }
            }
        }

        // ==== 2. RING BUFFER WRITER (Nouveau) ====
        let current_source_mode: u8 = current_source.load(Ordering::Relaxed);

        if current_source_mode == 0 { // 0 = LiveDecode
            let mut offset: usize = 0;

            while offset < adapted_samples.len() {
                if is_stopped.load(Ordering::Relaxed) {
                    break;
                }

                // ⚡ Réactivité seek : si l'utilisateur a demandé un seek pendant
                // qu'on est bloqué à pousser dans un ring buffer plein, on abandonne
                // le push en cours pour traiter le seek au plus vite. Sans ça, le
                // décodeur peut rester bloqué 20-100 ms à pousser un packet, ce qui
                // donne une latence ressentie à chaque seek pendant que le buffer
                // est rempli (fréquent juste après le démarrage).
                if seek_position.load(Ordering::Relaxed) != u64::MAX {
                    break;
                }
                // Boucle A-B : la sortie est passée d'elle-même au tampon complet.
                if current_source.load(Ordering::Relaxed) != 0 {
                    break;
                }

                // push_slice écrit le maximum possible et renvoie combien il en a écrit
                let written: usize = producer.push_slice(&adapted_samples[offset..]);
                offset += written;

                // S'il n'a rien pu écrire, c'est que le buffer est plein.
                // On attend 1ms pour laisser CPAL vider un peu le buffer.
                if written == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            }
        }
    }

    if !tail_flushed && !is_stopped.load(Ordering::Relaxed) && seek_position.load(Ordering::Relaxed) == u64::MAX {
        flush_resampler_tail(
            &mut resampler,
            channels,
            output_channels,
            &full_buffer_data,
            &current_source,
            &mut producer,
            &is_stopped,
        );
    }
    loops.set_ended(true);
    if !is_stopped.load(Ordering::Relaxed) {
        let mut fb = full_buffer_data.write().unwrap_or_else(|e| e.into_inner());
        if fb.owner() == owner {
            fb.set_complete(true);
        }
    }

    log::debug!(
        "🧵 Decoder thread terminé - {} frames décodées ({:.2}s)",
        total_frames_decoded,
        total_frames_decoded as f64 / source_sample_rate as f64
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{align_to, decode_thread, ends_near_declared_duration, SampleStore, TrackLoop, MAX_SAMPLES};
    use ringbuf::traits::Split;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize};
    use std::sync::{Arc, RwLock};
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;

    const RATE: u32 = 44_100;
    const SECONDS: u32 = 10;

    fn wav_bytes() -> Vec<u8> {
        let frames = RATE * SECONDS;
        let data_len = frames * 4;
        let mut v = Vec::with_capacity(44 + data_len as usize);
        v.extend(b"RIFF");
        v.extend((36 + data_len).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend(1u16.to_le_bytes());
        v.extend(2u16.to_le_bytes());
        v.extend(RATE.to_le_bytes());
        v.extend((RATE * 4).to_le_bytes());
        v.extend(4u16.to_le_bytes());
        v.extend(16u16.to_le_bytes());
        v.extend(b"data");
        v.extend(data_len.to_le_bytes());
        let mut x: u32 = 1;
        for _ in 0..frames * 2 {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            v.extend(((x >> 16) as i16).to_le_bytes());
        }
        v
    }

    /// Decodes the whole file, with an optional seek requested before the first packet.
    fn decode_all(output_rate: u32, seek: Option<f64>) -> Vec<f32> {
        decode_with(output_rate, seek, false).0
    }

    /// Décode tout ; rend le FullBuffer et le nombre d'échantillons passés par l'anneau.
    fn decode_with(output_rate: u32, seek: Option<f64>, live: bool) -> (Vec<f32>, usize) {
        decode_source(Box::new(std::io::Cursor::new(wav_bytes())), output_rate, seek, live)
    }

    /// Source qui échoue `fails` fois sur une lecture qui passe l'octet `at`, puis repart.
    struct Flaky {
        inner: std::io::Cursor<Vec<u8>>,
        at: u64,
        fails: u32,
    }

    impl std::io::Read for Flaky {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let pos = self.inner.position();
            if self.fails > 0 && pos <= self.at && pos + buf.len() as u64 > self.at {
                self.fails -= 1;
                return Err(std::io::Error::other("disque indisponible"));
            }
            std::io::Read::read(&mut self.inner, buf)
        }
    }

    impl std::io::Seek for Flaky {
        fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
            std::io::Seek::seek(&mut self.inner, to)
        }
    }

    impl symphonia::core::io::MediaSource for Flaky {
        fn is_seekable(&self) -> bool {
            true
        }

        fn byte_len(&self) -> Option<u64> {
            Some(self.inner.get_ref().len() as u64)
        }
    }

    fn flaky(fails: u32) -> Vec<f32> {
        let bytes = wav_bytes();
        let at = bytes.len() as u64 / 2;
        decode_source(Box::new(Flaky { inner: std::io::Cursor::new(bytes), at, fails }), RATE, None, false).0
    }

    fn decode_source(source: Box<dyn symphonia::core::io::MediaSource>, output_rate: u32, seek: Option<f64>, live: bool) -> (Vec<f32>, usize) {
        decode_part(source, output_rate, seek, live, None)
    }

    fn decode_part(
        source: Box<dyn symphonia::core::io::MediaSource>,
        output_rate: u32,
        seek: Option<f64>,
        live: bool,
        passage: Option<(u64, u64)>,
    ) -> (Vec<f32>, usize) {
        decode_looped(source, output_rate, seek, live, passage, Arc::new(TrackLoop::new(output_rate)))
    }

    fn decode_looped(
        source: Box<dyn symphonia::core::io::MediaSource>,
        output_rate: u32,
        seek: Option<f64>,
        live: bool,
        passage: Option<(u64, u64)>,
        loops: Arc<TrackLoop>,
    ) -> (Vec<f32>, usize) {
        let mss = MediaSourceStream::new(source, Default::default());
        let mut hint = Hint::new();
        hint.with_extension("wav");
        let mut format = symphonia::default::get_probe()
            .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
            .unwrap();
        let mut seconds = SECONDS as f64;
        if let Some((start, end)) = passage {
            let bounds = crate::core::cue::passage::Passage { start, end: Some(end), ..Default::default() };
            format = Box::new(crate::core::audio_player::passage::PassageReader::open(format, &bounds).unwrap());
            seconds = (end - start) as f64 / 75.0;
        }
        let track = format.tracks().iter().find(|t| t.codec_params.as_ref().and_then(|c| c.audio()).is_some()).unwrap();
        let track_id = track.id;
        let params = track.codec_params.as_ref().unwrap().audio().unwrap().clone();
        let (producer, mut consumer) = ringbuf::HeapRb::<f32>::new(1 << 18).split();
        let full_buffer = Arc::new(RwLock::new(SampleStore::owned_by(1)));
        // L'anneau est vidé à côté, comme le ferait la sortie : en direct, le décodeur l'attend.
        let done = Arc::new(AtomicBool::new(false));
        let drained = {
            let done = done.clone();
            std::thread::spawn(move || {
                use ringbuf::traits::{Consumer, Observer};
                let mut n = 0;
                let mut buf = vec![0f32; 4096];
                loop {
                    let got = consumer.pop_slice(&mut buf);
                    n += got;
                    if got == 0 {
                        if done.load(std::sync::atomic::Ordering::Relaxed) && consumer.is_empty() {
                            return n;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                }
            })
        };
        decode_thread(
            format,
            params,
            track_id,
            RATE,
            output_rate,
            2,
            2,
            producer,
            full_buffer.clone(),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU8::new(0)),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(seek.map_or(u64::MAX, f64::to_bits))),
            RATE,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU64::new(seconds.to_bits())),
            false,
            live,
            passage.is_some(),
            loops,
            MAX_SAMPLES,
        )
        .unwrap();
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        let through_ring = drained.join().unwrap();
        let decoded = full_buffer.read().unwrap().to_vec();
        (decoded, through_ring)
    }

    #[test]
    fn a_cue_track_plays_only_its_part() {
        let whole = decode_all(RATE, None);
        let (start, end) = (151, 601);
        let expected = &whole[start * 588 * 2..end * 588 * 2];
        let play = |source: Box<dyn symphonia::core::io::MediaSource>, seek| {
            decode_part(source, RATE, seek, false, Some((start as u64, end as u64))).0
        };
        let bytes = wav_bytes();
        assert!(play(Box::new(std::io::Cursor::new(bytes.clone())), None) == expected, "lecture simple");
        // Saut lointain : la suite, puis le début comblé, sans déborder sur les pistes voisines.
        assert!(play(Box::new(std::io::Cursor::new(bytes.clone())), Some(4.3)) == expected, "saut");
        let at = bytes.len() as u64 / 2;
        assert!(play(Box::new(Flaky { inner: std::io::Cursor::new(bytes), at, fails: 2 }), None) == expected, "reprise après une erreur de lecture");
    }

    #[test]
    fn a_passing_read_error_does_not_cut_the_track() {
        let reference = decode_all(RATE, None);
        let decoded = flaky(2);
        assert_eq!(decoded.len(), reference.len(), "le morceau s'est arrêté à l'erreur de lecture");
        assert!(decoded == reference, "la reprise a sauté ou doublé des échantillons");
    }

    #[test]
    fn a_cut_near_the_end_is_a_short_file_not_a_failure() {
        assert!(ends_near_declared_duration(236.0, 241.0));
        assert!(ends_near_declared_duration(9.0, 10.0));
        assert!(!ends_near_declared_duration(120.0, 241.0));
        assert!(!ends_near_declared_duration(5.0, 10.0));
        assert!(!ends_near_declared_duration(10.0, 0.0));
    }

    #[test]
    fn a_lasting_read_error_ends_the_track() {
        let decoded = flaky(u32::MAX);
        assert!(decoded.len() < (RATE * SECONDS * 2) as usize);
    }

    #[test]
    fn live_keeps_nothing_and_feeds_the_ring() {
        let (kept, through_ring) = decode_with(RATE, None, true);
        assert!(kept.is_empty(), "le direct ne doit rien garder en mémoire");
        assert_eq!(through_ring, (RATE * SECONDS * 2) as usize);
    }

    #[test]
    fn far_seek_rebuilds_the_whole_buffer() {
        let reference = decode_all(RATE, None);
        assert_eq!(reference.len(), (RATE * SECONDS * 2) as usize);
        let seeked = decode_all(RATE, Some(7.0));
        assert_eq!(seeked.len(), reference.len());
        assert!(seeked == reference, "seeked buffer differs from a straight decode");
    }

    /// Boucle A-B après un saut lointain : le début est décodé avant la fin du fichier, et le
    /// tampon reste le même qu'en lecture directe.
    #[test]
    fn a_loop_far_from_its_start_still_rebuilds_the_whole_buffer() {
        let play = |rate: u32| {
            let loops = Arc::new(TrackLoop::new(rate));
            loops.set(Some((1.0, Some(8.0))));
            let source = Box::new(std::io::Cursor::new(wav_bytes()));
            let decoded = decode_looped(source, rate, Some(7.0), false, None, loops.clone()).0;
            assert!(loops.holds(decoded.len() / 2), "fin du titre non signalée");
            decoded
        };
        assert!(play(RATE) == decode_all(RATE, None), "tampon différent d'une lecture directe");
        // Avec rééchantillonnage, B et sa marge sont loin du raccord : jamais de trou.
        let decoded = play(48_000);
        assert!(decoded.len().abs_diff(48_000 * SECONDS as usize * 2) <= 4096 * 2, "{}", decoded.len());
        assert!(!decoded.chunks(256).any(|c| c.len() == 256 && c.iter().all(|s| *s == 0.0)), "du vide dans le tampon");
    }

    #[test]
    fn a_resumed_packet_is_aligned_on_the_exact_sample() {
        let packet = || (0..20).map(|i| i as f32).collect::<Vec<_>>();
        let mut p = packet();
        assert!(!align_to(&mut p, 2, 100, 110), "tout le paquet est avant");
        let mut p = packet();
        assert!(align_to(&mut p, 2, 100, 104));
        assert_eq!(p[0], 8.0);
        let mut p = packet();
        assert!(align_to(&mut p, 2, 103, 100));
        assert_eq!((p.len(), p[5], p[6], p[7]), (26, 0.0, 0.0, 1.0));
    }

    #[test]
    fn far_seek_with_resampling_fills_the_start() {
        let reference = decode_all(48_000, None);
        let seeked = decode_all(48_000, Some(7.0));
        let start = (48_000 * 2 * 69 / 10) as usize;
        assert!(seeked[..start] == reference[..start], "start of the track was not rebuilt");
        assert!(seeked.len().abs_diff(reference.len()) <= 4096 * 2);
    }
}

#[cfg(all(test, target_os = "windows"))]
#[path = "audio_player/live_tests.rs"]
mod live_tests;

#[cfg(test)]
mod long_tests;
