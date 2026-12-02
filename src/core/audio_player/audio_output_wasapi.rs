//! Backend audio WASAPI exclusive mode pour Windows.
//!
//! Compilé uniquement sur Windows (le `#![cfg(target_os = "windows")]` global
//! masque le module sur les autres OS).
//!
//! # Pourquoi WASAPI exclusive ?
//!
//! Le mode partagé (par défaut, utilisé par CPAL) passe par l'**Audio Engine**
//! de Windows qui resample tout vers le sample rate configuré du device
//! (souvent 24-bit 48 kHz par défaut sur Windows 10/11) et mixe avec les
//! autres sources sonores. Un FLAC 96 kHz est donc resamplé en 48 kHz par
//! Windows avant d'atteindre le DAC. Ce n'est PAS du bit-perfect.
//!
//! Le mode **exclusive** :
//! - Bypass complet de l'Audio Engine Windows
//! - L'app prend possession exclusive du DAC
//! - Le format envoyé au DAC correspond exactement au fichier source (si le
//!   DAC le supporte)
//! - Vraie sortie bit-perfect

#![cfg(target_os = "windows")]

use crate::core::audio_player::output::samples;
use crate::core::audio_player::output::dop_engine::{DopRenderCtl, WARMUP_S};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use ringbuf::traits::Consumer;
use wasapi::{
    Direction, DeviceEnumerator, SampleType, ShareMode, StreamMode, WaveFormat,
    initialize_mta,
};

// ============================================================================
// Initialisation COM — par-thread (PAS process-wide)
// ============================================================================
//
// WASAPI utilise COM. Sous Windows, COM est initialisé **par thread** dans
// soit l'apartment MTA (Multi-Threaded), soit STA (Single-Threaded). Un
// thread ne peut PAS changer d'apartment après son init.
//
// Tauri initialise ses worker threads en STA. Si on appelle `initialize_mta`
// depuis une commande Tauri, on obtient `RPC_E_CHANGED_MODE (0x80010106)`.
//
// Solution :
// 1. **Stockage thread_local** : on garde un flag par thread pour savoir si
//    on a déjà tenté l'init, et son résultat.
// 2. **Helper `run_on_mta_thread`** : pour les opérations one-shot (énumération
//    devices, format negotiation), on spawn un thread frais qui peut init MTA
//    proprement, puis on join. Coût ~2 ms, négligeable pour ces ops.
// 3. **Render thread** : `run_wasapi_playback` est censé être appelé depuis
//    un thread dédié à la lecture — il init MTA sur lui-même au démarrage.

thread_local! {
    static COM_INIT_STATE: Cell<ComInitState> = const { Cell::new(ComInitState::Untried) };
}

#[derive(Debug, Clone, Copy)]
enum ComInitState {
    Untried,
    OkMta,
    Failed,
}

/// Init COM en MTA sur le thread courant. Idempotent : ne retente pas si
/// déjà tenté. À utiliser **uniquement sur un thread où on contrôle l'init**
/// (thread spawné, thread audio dédié) — JAMAIS sur un thread Tauri (déjà STA).
fn ensure_com_initialized_current_thread() -> Result<(), String> {
    COM_INIT_STATE.with(|cell| match cell.get() {
        ComInitState::OkMta => Ok(()),
        ComInitState::Failed => Err("COM init already failed on this thread".into()),
        ComInitState::Untried => {
            let hr = initialize_mta();
            if hr.is_ok() {
                cell.set(ComInitState::OkMta);
                Ok(())
            } else {
                cell.set(ComInitState::Failed);
                Err(format!(
                    "CoInitializeEx (MTA) failed: HRESULT 0x{:08X} (probably called from a thread already in STA)",
                    hr.0
                ))
            }
        }
    })
}

/// Exécute `f` sur un thread frais, init MTA d'abord. Renvoie le résultat.
/// Utilisé par les commandes Tauri (`wasapi_*_command`) qui sont appelées
/// depuis un thread Tauri en STA — on ne peut pas faire MTA sur ce thread,
/// donc on délègue à un thread propre.
fn run_on_mta_thread<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    std::thread::spawn(move || {
        ensure_com_initialized_current_thread()?;
        f()
    })
    .join()
    .map_err(|e| format!("WASAPI worker thread panic: {e:?}"))?
}

// ============================================================================
// Erreurs typées
// ============================================================================

#[derive(Debug)]
pub enum WasapiPlayerError {
    /// Init COM impossible (très rare).
    ComInit(String),
    /// Pas de device de sortie audio détecté.
    NoDevice(String),
    /// Aucun format compatible trouvé entre la source et le DAC.
    NoFormat(String),
    /// AudioClient::initialize() a échoué (device occupé, format rejeté in extremis…).
    InitFailed(String),
    /// Erreur runtime pendant la lecture (perte de device, etc.).
    Runtime(String),
}

impl std::fmt::Display for WasapiPlayerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WasapiPlayerError::ComInit(m) => write!(f, "WASAPI COM init: {m}"),
            WasapiPlayerError::NoDevice(m) => write!(f, "WASAPI device: {m}"),
            WasapiPlayerError::NoFormat(m) => write!(f, "WASAPI format: {m}"),
            WasapiPlayerError::InitFailed(m) => write!(f, "WASAPI init: {m}"),
            WasapiPlayerError::Runtime(m) => write!(f, "WASAPI runtime: {m}"),
        }
    }
}

impl std::error::Error for WasapiPlayerError {}

// ============================================================================
// Énumération des devices (utilitaires UI)
// ============================================================================

#[derive(Debug, Clone)]
pub struct WasapiDevice {
    pub id: String,
    pub friendly_name: String,
}

pub fn list_output_devices() -> Result<Vec<WasapiDevice>, String> {
    run_on_mta_thread(|| {
        let enumerator = DeviceEnumerator::new()
            .map_err(|e| format!("DeviceEnumerator::new: {:?}", e))?;
        let collection = enumerator
            .get_device_collection(Direction::Render)
            .map_err(|e| format!("get_device_collection: {:?}", e))?;
        let count = collection
            .get_nbr_devices()
            .map_err(|e| format!("get_nbr_devices: {:?}", e))?;

        let mut devices = Vec::with_capacity(count as usize);
        for i in 0..count {
            if let Ok(dev) = collection.get_device_at_index(i) {
                let id = dev.get_id().unwrap_or_else(|_| format!("device-{i}"));
                let name = dev
                    .get_friendlyname()
                    .unwrap_or_else(|_| format!("Device {i}"));
                devices.push(WasapiDevice {
                    id,
                    friendly_name: name,
                });
            }
        }
        Ok(devices)
    })
}

/// Bus de l'adaptateur derrière une sortie : « USB », « HDAUDIO », « BTHENUM »…
pub fn endpoint_bus(device_id: &str) -> Option<String> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_DevNode_PropertyW, CM_Get_Parent, CM_Locate_DevNodeW, CM_LOCATE_DEVNODE_NORMAL, CR_SUCCESS,
    };
    use windows::Win32::Devices::Properties::{DEVPKEY_Device_EnumeratorName, DEVPROPTYPE};
    use windows::core::PCWSTR;

    let instance: Vec<u16> = format!(r"SWD\MMDEVAPI\{device_id}").encode_utf16().chain([0]).collect();
    let mut node = 0u32;
    let mut parent = 0u32;
    let mut genre = DEVPROPTYPE::default();
    let mut buffer = [0u16; 64];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    // SAFETY : tampons locaux dimensionnés, pointeurs valides le temps des appels.
    unsafe {
        if CM_Locate_DevNodeW(&mut node, PCWSTR(instance.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS
            || CM_Get_Parent(&mut parent, node, 0) != CR_SUCCESS
            || CM_Get_DevNode_PropertyW(
                parent,
                &DEVPKEY_Device_EnumeratorName,
                &mut genre,
                Some(buffer.as_mut_ptr().cast()),
                &mut size,
                0,
            ) != CR_SUCCESS
        {
            return None;
        }
    }
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..end])).filter(|s| !s.is_empty())
}

pub fn default_output_device_name() -> Result<String, String> {
    run_on_mta_thread(|| {
        let enumerator = DeviceEnumerator::new()
            .map_err(|e| format!("DeviceEnumerator::new: {:?}", e))?;
        let dev = enumerator
            .get_default_device(Direction::Render)
            .map_err(|e| format!("get_default_device: {:?}", e))?;
        dev.get_friendlyname()
            .map_err(|e| format!("get_friendlyname: {:?}", e))
    })
}

// ============================================================================
// Capacités réelles par device (probing WASAPI)
// ============================================================================

/// Résultat du probing WASAPI d'un device de sortie.
///
/// Contrairement à CPAL sur Windows (qui expose la table shared-mode uniforme
/// pour tous les endpoints), ce probing interroge le driver du DAC via
/// `AudioClient::is_supported()` pour chaque combinaison (rate, bit_depth,
/// mode). Résultat : capacités réelles de l'endpoint sélectionné.
#[derive(Debug, Clone)]
pub struct WasapiCapabilities {
    /// Sample rates acceptés en mode Exclusive (bypass mixer Windows).
    pub exclusive_rates: Vec<u32>,
    /// Bit-depths acceptés en mode Exclusive (16/24/32).
    pub exclusive_bit_depths: Vec<u16>,
    /// Sample rates acceptés en mode Shared (mixer Windows actif).
    pub shared_rates: Vec<u32>,
    /// Format "mix" par défaut du device (celui utilisé par Windows quand
    /// une app ne demande rien de spécifique).
    pub mix_rate: Option<u32>,
    pub mix_bit_depth: Option<u16>,
    pub mix_channels: Option<u16>,
}

/// Sample rates PCM audiophiles standard qu'on teste. Focalisé musique —
/// pas la peine d'itérer sur 8000 Hz et autres rates telephonie.
const PROBE_RATES: &[u32] = &[
    44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000, 705_600, 768_000,
];

/// Formats PCM entiers testés, en `(bits stockés, bits valides)`.
/// Le 24 bits a **deux** représentations WASAPI : 24 sur 3 octets (S24_3LE) et
/// 24 sur 4 octets (S24_4LE). Beaucoup de pilotes DAC USB n'en exposent qu'une ;
/// ne tester que S24_4LE faisait tomber sur du 16 bits.
const PROBE_FORMATS: &[(u16, u16)] = &[
    (24, 24), // S24_3LE — 24 bits packed
    (32, 24), // S24_4LE — 24 bits dans un mot 32
    (32, 32), // S32_LE
    (16, 16), // S16_LE — repli
];

/// Probing des capacités d'un device identifié par son ID WASAPI.
///
/// Le `device_id` provient de `WasapiDevice::id` (chaîne interne renvoyée
/// par `IMMDevice::GetId`). On itère l'énumération pour retrouver le device
/// avec cet ID, puis on probe chaque combinaison.
///
/// Coût typique : ~200-500 ms par device (10 rates × 3 bit-depths × 2 modes
/// = 60 probes, chacune ~5 ms).
pub fn probe_device_capabilities(device_id: String) -> Result<WasapiCapabilities, String> {
    run_on_mta_thread(move || {
        let enumerator = DeviceEnumerator::new()
            .map_err(|e| format!("DeviceEnumerator::new: {:?}", e))?;
        let collection = enumerator
            .get_device_collection(Direction::Render)
            .map_err(|e| format!("get_device_collection: {:?}", e))?;
        let count = collection
            .get_nbr_devices()
            .map_err(|e| format!("get_nbr_devices: {:?}", e))?;

        // Retrouve le device par ID.
        let mut device = None;
        for i in 0..count {
            if let Ok(dev) = collection.get_device_at_index(i) {
                if let Ok(id) = dev.get_id() {
                    if id == device_id {
                        device = Some(dev);
                        break;
                    }
                }
            }
        }
        let device = device.ok_or_else(|| format!("Device ID not found: {device_id}"))?;
        let audio_client = device
            .get_iaudioclient()
            .map_err(|e| format!("get_iaudioclient: {:?}", e))?;

        // Mix format par défaut — celui négocié par Windows en shared mode.
        // C'est aussi une bonne base pour le nombre de canaux natif.
        let (mix_rate, mix_bit_depth, mix_channels) = match audio_client.get_mixformat() {
            Ok(fmt) => (
                Some(fmt.get_samplespersec()),
                Some(fmt.get_bitspersample() as u16),
                Some(fmt.get_nchannels()),
            ),
            Err(_) => (None, None, None),
        };

        // Canaux à tester : toujours stereo d'abord (99% des DACs musicaux
        // n'acceptent QUE le stereo en exclusive, même si Windows mixe en 8ch
        // pour HDMI). Ajoute mix_channels s'il diffère (pour couvrir les vrais
        // surround et le mono).
        let mut probe_channels_list: Vec<u16> = vec![2];
        if let Some(mc) = mix_channels {
            if mc != 2 {
                probe_channels_list.push(mc);
            }
        }

        let mut exclusive_rates_set = std::collections::BTreeSet::<u32>::new();
        let mut exclusive_bit_depths_set = std::collections::BTreeSet::<u16>::new();
        let mut shared_rates_set = std::collections::BTreeSet::<u32>::new();

        for &channels in &probe_channels_list {
            for &rate in PROBE_RATES {
                for &(storage_bits, valid_bits) in PROBE_FORMATS {
                    let bits = valid_bits;
                    let fmt = WaveFormat::new(
                        storage_bits as usize,
                        valid_bits as usize,
                        SampleType::Int,
                        rate as usize,
                        channels as usize,
                        None,
                    );

                    if audio_client.is_supported_exclusive_with_quirks(&fmt).is_ok() {
                        exclusive_rates_set.insert(rate);
                        exclusive_bit_depths_set.insert(bits);
                    }
                    // Shared mode : seuls les rates avec le mix bit-depth
                    // passent en pratique (Windows resample tout).
                    if Some(bits) == mix_bit_depth
                        && audio_client.is_supported(&fmt, ShareMode::Shared).is_ok()
                    {
                        shared_rates_set.insert(rate);
                    }
                }
            }
        }

        Ok(WasapiCapabilities {
            exclusive_rates: exclusive_rates_set.into_iter().collect(),
            exclusive_bit_depths: exclusive_bit_depths_set.into_iter().collect(),
            shared_rates: shared_rates_set.into_iter().collect(),
            mix_rate,
            mix_bit_depth,
            mix_channels,
        })
    })
}

// ============================================================================
// Format negotiation
// ============================================================================

/// Format audio négocié et accepté par le device en mode exclusive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiatedFormat {
    pub sample_rate: u32,
    pub channels: u16,
    /// Bits **significatifs** par échantillon (16 / 24 / 32).
    pub bits_per_sample: u16,
    /// Bits **stockés** par échantillon dans le conteneur WASAPI (16 / 24 / 32).
    /// Le 24 bits peut être stocké sur 3 octets (S24_3LE) ou 4 (S24_4LE).
    pub storage_bits: u16,
    pub sample_type: WasapiSampleType,
    /// Descripteur WAVEFORMATEXTENSIBLE **tel qu'accepté par le pilote** :
    /// le helper à tolérances peut retenir un masque de canaux non standard.
    pub wave_format: WaveFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasapiSampleType {
    /// PCM entier signé (16 ou 24 bits stockés sur 32, etc.)
    Int,
    /// PCM flottant (rare en exclusive, certains DAC l'acceptent)
    Float,
}

/// Tente de trouver un format que le DAC supporte en exclusive mode.
/// Stratégie hiérarchique :
///   1. Format natif du fichier (source_rate, 24-bit Int) — idéal bit-perfect
///   2. Sample rates audiophiles standards en cascade : 96k, 88.2k, 48k, 44.1k
///   3. Bit depths : 24 puis 16 (16 si DAC ne supporte pas 24)
///
/// Renvoie le PREMIER format accepté, ou `NoFormat` si rien ne passe.
/// Cherche un device WASAPI par friendly_name (substring match).
/// Si `preferred_name` est None ou aucun match, retombe sur le default Windows.
/// À appeler DANS un thread MTA.
pub(crate) fn resolve_wasapi_device(
    enumerator: &DeviceEnumerator,
    preferred_name: Option<&str>,
) -> Result<wasapi::Device, String> {
    if let Some(target) = preferred_name {
        if let Ok(collection) = enumerator.get_device_collection(Direction::Render) {
            if let Ok(count) = collection.get_nbr_devices() {
                // Passe 1 : match EXACT (le nom CPAL complet "Nom (Fabricant)"
                // correspond typiquement exactement au friendly_name WASAPI).
                for i in 0..count {
                    if let Ok(dev) = collection.get_device_at_index(i) {
                        if let Ok(friendly) = dev.get_friendlyname() {
                            if friendly == target {
                                log::info!("🎚️  WASAPI: device ciblé (exact) '{}'", friendly);
                                return Ok(dev);
                            }
                        }
                    }
                }
                // Passe 2 : substring bidirectionnel (fallback si les noms
                // CPAL/WASAPI diffèrent légèrement). On garde le PREMIER match
                // mais seulement après avoir épuisé les matchs exacts, ce qui
                // évite qu'un nom ambigu ("Haut-parleurs") capture le mauvais
                // endpoint avant le bon.
                for i in 0..count {
                    if let Ok(dev) = collection.get_device_at_index(i) {
                        if let Ok(friendly) = dev.get_friendlyname() {
                            if friendly.contains(target) || target.contains(friendly.as_str()) {
                                log::info!(
                                    "🎚️  WASAPI: device ciblé (substring) '{}' pour '{}'",
                                    friendly, target
                                );
                                return Ok(dev);
                            }
                        }
                    }
                }
            }
        }
        log::warn!(
            "🎚️  WASAPI: device '{}' non trouvé, fallback default Windows",
            target
        );
    }
    enumerator
        .get_default_device(Direction::Render)
        .map_err(|e| format!("get_default_device: {e:?}"))
}

/// Début du message quand le DAC n'accepte aucun format exclusif.
pub const NO_FORMAT: &str = "Aucun format exclusive trouvé";

pub fn try_negotiate_exclusive_format(
    source_rate: u32,
    channels: u16,
    preferred_device_name: Option<String>,
) -> Result<NegotiatedFormat, WasapiPlayerError> {
    // Délégué à un thread frais (Tauri thread = STA, incompatible MTA).
    run_on_mta_thread(move || {
        let enumerator = DeviceEnumerator::new()
            .map_err(|e| format!("DeviceEnumerator: {e:?}"))?;
        let device = resolve_wasapi_device(&enumerator, preferred_device_name.as_deref())?;
        let audio_client = device
            .get_iaudioclient()
            .map_err(|e| format!("get_iaudioclient: {e:?}"))?;

        // Construit la liste des candidats : sample rate source d'abord pour
        // viser le bit-perfect, puis fallback hiérarchique sur les rates
        // audiophiles standards. Doublons déduplés.
        let mut candidates_rates = vec![source_rate];
        for &rate in &[96_000u32, 88_200, 48_000, 44_100] {
            if !candidates_rates.contains(&rate) {
                candidates_rates.push(rate);
            }
        }

        // Pour chaque rate, on essaie toutes les représentations PCM : 24 bits
        // packed, 24 bits dans 32, 32 bits, puis 16 bits en repli. Le premier
        // accepté est retenu — et c'est CE descripteur qui rouvre le flux.
        // `is_supported_exclusive_with_quirks` réessaie aussi les masques de
        // canaux que les pilotes DAC USB acceptent réellement.
        for rate in &candidates_rates {
            for &(storage_bits, valid_bits) in PROBE_FORMATS {
                let fmt = WaveFormat::new(
                    storage_bits as usize,
                    valid_bits as usize,
                    SampleType::Int,
                    *rate as usize,
                    channels as usize,
                    None,
                );
                match audio_client.is_supported_exclusive_with_quirks(&fmt) {
                    Ok(accepted) => {
                        log::info!(
                            "🎚️  WASAPI exclusive: format négocié {} Hz / {}-bit sur {}-bit / {} canaux (masque {:#x})",
                            rate, valid_bits, storage_bits, channels, accepted.get_dwchannelmask()
                        );
                        return Ok(NegotiatedFormat {
                            sample_rate: *rate,
                            channels,
                            bits_per_sample: valid_bits,
                            storage_bits,
                            sample_type: WasapiSampleType::Int,
                            wave_format: accepted,
                        });
                    }
                    Err(e) => log::debug!(
                        "🎚️  WASAPI exclusive: {} Hz / {}-bit sur {}-bit refusé ({e:?})",
                        rate, valid_bits, storage_bits
                    ),
                }
            }
        }
        Err(format!(
            "{NO_FORMAT} pour {channels} canaux (essayés : {} Hz × 24/24, 24/32, 32/32, 16/16)",
            candidates_rates
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ))
    })
    .map_err(WasapiPlayerError::NoFormat)
}

// ============================================================================
// Player WASAPI — Render thread event-driven
// ============================================================================

/// Période du flux exclusif : celle que le pilote annonce par défaut (10 ms le plus
/// souvent). Une période plus longue imposée fait grésiller certains appareils USB
/// (Creative Pebble V3 à 20 ms), même sur une sinusoïde pure.
fn exclusive_period(audio_client: &wasapi::AudioClient, format: &WaveFormat) -> Result<i64, WasapiPlayerError> {
    let (default_period, _minimum) = audio_client
        .get_device_period()
        .map_err(|e| WasapiPlayerError::InitFailed(format!("get_device_period: {e:?}")))?;
    audio_client
        .calculate_aligned_period_near(default_period, Some(128), format)
        .map_err(|e| WasapiPlayerError::InitFailed(format!("calculate_aligned_period: {e:?}")))
}

/// Priorité « Pro Audio » (MMCSS) du fil de rendu, rendue à sa disparition : avec une
/// période de 10 ms, un fil ordinaire retardé par l'interface laisserait la carte à court.
struct ProAudioPriority(Option<windows::Win32::Foundation::HANDLE>);

impl ProAudioPriority {
    fn raise() -> Self {
        let mut task_index = 0u32;
        match unsafe { windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW(windows::core::w!("Pro Audio"), &mut task_index) } {
            Ok(handle) => Self(Some(handle)),
            Err(e) => {
                log::warn!("🎚️  Priorité Pro Audio refusée : {e}");
                Self(None)
            }
        }
    }
}

impl Drop for ProAudioPriority {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            let _ = unsafe { windows::Win32::System::Threading::AvRevertMmThreadCharacteristics(handle) };
        }
    }
}

/// État partagé de la voie Symphonia dont le render loop WASAPI a besoin pour
/// gérer les deux modes de lecture (comme le fait CPAL) :
/// - **LiveDecode** (`current_source == 0`) : consomme le ring buffer.
/// - **FullBuffer** (`current_source == 1`) : lit dans `full_buffer_data`.
///
/// Le décodeur bascule en FullBuffer après un court pré-remplissage (~2000
/// samples) pour TOUS les profils, donc WASAPI DOIT gérer ce mode sous peine
/// de ne rien lire (ring buffer figé après le switch).
pub struct WasapiSymphoniaState {
    pub current_source: Arc<AtomicU8>,
    pub full_buffer_data: Arc<RwLock<Vec<f32>>>,
    pub full_buffer_cursor: Arc<AtomicUsize>,
    pub is_full_buffer_ready: Arc<AtomicBool>,
    pub pending_seek_frames: Arc<AtomicUsize>,
    pub output_channels: u16,
}

/// Lecture d'une piste dans l'anneau du décodeur (le type concret varie selon l'appelant).
pub trait SourcePcm: Send {
    fn read(&mut self, output: &mut [f32]) -> usize;
    fn clear(&mut self);
}

impl<C: Consumer<Item = f32> + Send> SourcePcm for C {
    fn read(&mut self, output: &mut [f32]) -> usize {
        self.pop_slice(output)
    }
    fn clear(&mut self) {
        let n = self.occupied_len();
        self.skip(n);
    }
}

/// Une piste confiée au moteur exclusif : sa source et ses signaux.
pub struct TrackStream {
    pub source: Box<dyn SourcePcm>,
    pub is_paused: Arc<AtomicBool>,
    pub is_stopped: Arc<AtomicBool>,
    /// Propre à la piste : `is_stopped` est commun au lecteur et repasse à faux.
    pub end: Arc<AtomicBool>,
    pub volume: Arc<AtomicU8>,
    pub current_position_frames: Arc<AtomicUsize>,
    pub seek_flush: Arc<AtomicBool>,
    pub sym: WasapiSymphoniaState,
    /// Levé au premier tampon de cette piste réellement écrit au DAC.
    pub stream_ready: Arc<AtomicBool>,
}

/// Sans piste depuis ce délai, le moteur rend le DAC (aux autres applications).
const INACTIVITY: Duration = Duration::from_secs(5);

/// Moteur WASAPI exclusif persistant : le DAC reste ouvert d'une piste à l'autre tant que
/// le format ne change pas — l'ouverture coûte 1,5 à 2,5 s sur un DAC USB. Les pistes
/// arrivent par `next` ; entre deux, du silence.
pub fn run_exclusive_engine(
    format: NegotiatedFormat,
    preferred_device_name: Option<String>,
    next: Arc<std::sync::Mutex<Option<TrackStream>>>,
    stop: Arc<AtomicBool>,
) -> Result<(), WasapiPlayerError> {
    let mut track: Option<TrackStream> = None;
    let issue = engine_inner(format, preferred_device_name, &next, &stop, &mut track);
    // Personne n'attend un signal qui ne viendra plus.
    if let Some(p) = track.take() {
        p.stream_ready.store(true, Ordering::Release);
    }
    if let Some(p) = next.lock().unwrap_or_else(|e| e.into_inner()).take() {
        p.stream_ready.store(true, Ordering::Release);
    }
    issue
}

fn engine_inner(
    format: NegotiatedFormat,
    preferred_device_name: Option<String>,
    next: &std::sync::Mutex<Option<TrackStream>>,
    stop: &AtomicBool,
    track: &mut Option<TrackStream>,
) -> Result<(), WasapiPlayerError> {
    let mut phases = crate::core::audio_player::startup_timer::StartupTimer::new();

    ensure_com_initialized_current_thread().map_err(WasapiPlayerError::ComInit)?;
    phases.mark("init COM");

    let enumerator = DeviceEnumerator::new()
        .map_err(|e| WasapiPlayerError::NoDevice(format!("DeviceEnumerator: {e:?}")))?;
    let device = resolve_wasapi_device(&enumerator, preferred_device_name.as_deref())
        .map_err(WasapiPlayerError::NoDevice)?;
    let mut audio_client = device
        .get_iaudioclient()
        .map_err(|e| WasapiPlayerError::NoDevice(format!("get_iaudioclient: {e:?}")))?;
    phases.mark("ouverture du device");

    // On réutilise le descripteur EXACT accepté pendant la négociation : le
    // helper à tolérances peut avoir retenu un masque de canaux non standard.
    let wave_fmt = format.wave_format.clone();
    let bytes_per_frame = wave_fmt.get_blockalign() as usize;

    let period_hns = exclusive_period(&audio_client, &wave_fmt)?;
    phases.mark("format et période");

    audio_client
        .initialize_client(&wave_fmt, Direction::Render, StreamMode::EventsExclusive { period_hns }, None)
        .map_err(|e| WasapiPlayerError::InitFailed(format!(
            "initialize_client (likely device busy or format rejected): {e:?}"
        )))?;
    // Le pilote reprend l'endpoint et règle le DAC : c'est l'étape qui coûte.
    phases.mark("prise exclusive du périphérique");

    let event_handle = audio_client
        .set_get_eventhandle()
        .map_err(|e| WasapiPlayerError::InitFailed(format!("set_get_eventhandle: {e:?}")))?;
    let render_client = audio_client
        .get_audiorenderclient()
        .map_err(|e| WasapiPlayerError::InitFailed(format!("get_audiorenderclient: {e:?}")))?;
    // Tampon rempli de silence avant le démarrage : sinon le premier cycle joue son contenu indéfini.
    if let Ok(frames) = audio_client.get_available_space_in_frames() {
        let _ = render_client.write_to_device(&vec![0u8; frames as usize * bytes_per_frame], None);
    }
    let _priority = ProAudioPriority::raise();
    audio_client
        .start_stream()
        .map_err(|e| WasapiPlayerError::InitFailed(format!("start_stream: {e:?}")))?;
    phases.mark("démarrage du flux");

    log::info!(
        "▶️  WASAPI exclusive: moteur démarré ({} Hz, {}-bit, {} ch, period {} ms)",
        format.sample_rate,
        format.bits_per_sample,
        format.channels,
        period_hns / 10_000
    );

    let mut interleaved_f32: Vec<f32> = Vec::new();
    let mut output_bytes: Vec<u8> = Vec::new();
    let mut fade_in_samples: usize = 0;
    let mut first_buffer = false;
    let mut render_timer = true;
    let mut free_since = std::time::Instant::now();
    // Diagnostic underrun PCM : `popped` plus court que `needed_samples` = blanc audible.
    let mut underruns: usize = 0;

    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }

        // Une nouvelle piste remplace la courante (passage direct, sans rouvrir le DAC).
        if let Some(new_value) = next.lock().unwrap_or_else(|e| e.into_inner()).take() {
            if let Some(previous) = track.replace(new_value) {
                previous.stream_ready.store(true, Ordering::Release);
            }
            first_buffer = false;
            fade_in_samples = 0;
        }
        if track.as_ref().is_some_and(|p| p.end.load(Ordering::Relaxed) || p.is_stopped.load(Ordering::Relaxed)) {
            if let Some(p) = track.take() {
                p.stream_ready.store(true, Ordering::Release);
            }
            free_since = std::time::Instant::now();
        }
        if track.is_none() && free_since.elapsed() >= INACTIVITY {
            break;
        }

        if event_handle.wait_for_event(100).is_err() {
            continue;
        }
        let available = match audio_client.get_available_space_in_frames() {
            Ok(n) => n as usize,
            Err(e) => {
                log::warn!("get_available_space_in_frames failed: {e:?}");
                continue;
            }
        };
        if available == 0 {
            continue;
        }

        // Sans piste ou en pause : du silence, le DAC reste verrouillé.
        let Some(p) = track.as_mut().filter(|p| !p.is_paused.load(Ordering::Relaxed)) else {
            output_bytes.clear();
            output_bytes.resize(available * bytes_per_frame, 0);
            if let Err(e) = render_client.write_to_device(&output_bytes, None) {
                log::warn!("write silence: {e:?}");
            }
            continue;
        };
        let needed_samples = available * format.channels as usize;

        // Saut : on vide l'anneau, on repositionne le FullBuffer, silence puis fondu.
        if p.seek_flush.load(Ordering::Acquire) {
            p.source.clear();
            let target = p.sym.pending_seek_frames.load(Ordering::Acquire);
            let new_frames = if target != usize::MAX {
                p.sym.pending_seek_frames.store(usize::MAX, Ordering::Relaxed);
                p.current_position_frames.store(target, Ordering::Relaxed);
                target
            } else {
                p.current_position_frames.load(Ordering::Relaxed)
            };
            p.sym.full_buffer_cursor.store(new_frames * p.sym.output_channels as usize, Ordering::Relaxed);
            p.seek_flush.store(false, Ordering::Release);
            fade_in_samples = samples::FADE;
            output_bytes.clear();
            output_bytes.resize(available * bytes_per_frame, 0);
            if let Err(e) = render_client.write_to_device(&output_bytes, None) {
                log::warn!("write silence post-seek: {e:?}");
            }
            continue;
        }

        // LiveDecode (anneau) ou FullBuffer (piste décodée en RAM).
        interleaved_f32.clear();
        interleaved_f32.resize(needed_samples, 0.0);
        let source_mode = p.sym.current_source.load(Ordering::Acquire);
        let popped: usize = if source_mode == 0 {
            p.source.read(&mut interleaved_f32)
        } else if p.sym.is_full_buffer_ready.load(Ordering::Relaxed) {
            match p.sym.full_buffer_data.read() {
                Ok(fb) => {
                    let cursor = p.sym.full_buffer_cursor.load(Ordering::Relaxed);
                    let n = fb.len().saturating_sub(cursor).min(needed_samples);
                    if n > 0 {
                        interleaved_f32[..n].copy_from_slice(&fb[cursor..cursor + n]);
                        p.sym.full_buffer_cursor.fetch_add(n, Ordering::Relaxed);
                    }
                    n
                }
                Err(_) => 0,
            }
        } else {
            0
        };
        if popped < needed_samples {
            // Tampon à sec : fondu court sur la fin de ce qu'on a évite le clic
            // d'une coupure sèche vers le silence. Jamais sur une frontière
            // gapless (là, popped == needed_samples).
            let fade = popped.min(
                (format.sample_rate as f32 * 0.02) as usize * format.channels as usize,
            );
            if fade > 1 {
                samples::fade_out_tail(&mut interleaved_f32[popped - fade..popped]);
            }
            underruns += 1;
            if underruns <= 20 || underruns % 500 == 0 {
                log::warn!(
                    "⚠️ [WASAPI PCM] underrun #{} : {}/{} samples (source={}, pos={})",
                    underruns,
                    popped,
                    needed_samples,
                    source_mode,
                    p.current_position_frames.load(Ordering::Relaxed)
                );
            }
        }
        interleaved_f32[popped..].fill(0.0);

        if popped > 0 {
            if source_mode == 1 {
                let cursor = p.sym.full_buffer_cursor.load(Ordering::Relaxed);
                p.current_position_frames.store(cursor / p.sym.output_channels as usize, Ordering::Relaxed);
            } else {
                p.current_position_frames.fetch_add(popped / format.channels as usize, Ordering::Relaxed);
            }
        }

        // Volume, Replay Gain et fondu ; neutres, ils laissent les échantillons intacts.
        let vol = p.volume.load(Ordering::Relaxed) as f32 / 100.0
            * crate::core::audio_player::replay_gain::current_factor();
        samples::apply_gain(&mut interleaved_f32, vol, &mut fade_in_samples, 1.0);

        output_bytes.clear();
        output_bytes.reserve(available * bytes_per_frame);
        match (format.bits_per_sample, format.storage_bits, format.sample_type) {
            (16, 16, WasapiSampleType::Int) => {
                for s in &interleaved_f32 {
                    output_bytes.extend_from_slice(&samples::to_i16(*s).to_le_bytes());
                }
            }
            // S24_3LE : 24 bits utiles, 3 octets par échantillon.
            (24, 24, WasapiSampleType::Int) => {
                for s in &interleaved_f32 {
                    let v = samples::to_i24(*s).to_le_bytes();
                    output_bytes.extend_from_slice(&v[..3]);
                }
            }
            // S24_4LE : 24 bits utiles dans les bits hauts d'un mot de 32.
            (24, 32, WasapiSampleType::Int) => {
                for s in &interleaved_f32 {
                    output_bytes.extend_from_slice(&(samples::to_i24(*s) << 8).to_le_bytes());
                }
            }
            // S32_LE.
            (32, 32, WasapiSampleType::Int) => {
                for s in &interleaved_f32 {
                    output_bytes.extend_from_slice(&samples::to_i32(*s).to_le_bytes());
                }
            }
            _ => {
                return Err(WasapiPlayerError::Runtime(format!(
                    "Format inattendu : {}-bit sur {}-bit {:?}",
                    format.bits_per_sample, format.storage_bits, format.sample_type
                )));
            }
        }

        match render_client.write_to_device(&output_bytes, None) {
            Ok(()) => {
                if !first_buffer {
                    first_buffer = true;
                    p.stream_ready.store(true, Ordering::Release);
                    if render_timer {
                        render_timer = false;
                        phases.mark("attente du premier événement");
                        phases.finish("fil de rendu WASAPI");
                    }
                }
            }
            Err(e) => log::warn!("write_to_device: {e:?}"),
        }
    }

    if let Err(e) = audio_client.stop_stream() {
        log::warn!("stop_stream: {e:?}");
    }
    log::info!("⏹  WASAPI exclusive: moteur arrêté, DAC rendu");
    Ok(())
}

// ============================================================================
// Player WASAPI — Render thread DoP (DSD over PCM), passthrough bit-perfect
// ============================================================================

/// Écrit un bloc de `frames` trames DoP au DAC en posant le marqueur
/// (0x05/0xFA) sur CHAQUE trame via un compteur unique et continu `marker_b`.
///
/// `payloads` = échantillons payload interleavés (sans marqueur, sortie de
/// l'encodeur). S'il est plus court que `frames * channels`, le reste est
/// complété par du **silence DoP** — c'est ce qui garantit la continuité du
/// marqueur à la jonction silence↔musique (une seule source de marqueur pour
/// tout le stream → jamais deux marqueurs identiques consécutifs → pas de clic).
#[inline]
fn write_dop_block(
    render_client: &wasapi::AudioRenderClient,
    output_bytes: &mut Vec<u8>,
    payloads: &[i32],
    channels: usize,
    marker_b: &mut bool,
    frames: usize,
    bytes_per_sample: usize,
) {
    use crate::core::audio_decoder::dsd::dop_encoder::{dop_silence_payload, stamp_marker};
    output_bytes.clear();
    output_bytes.reserve(frames * channels * bytes_per_sample);
    let mut idx = 0usize;
    for _ in 0..frames {
        let mk = *marker_b;
        for _ in 0..channels {
            let p = if idx < payloads.len() {
                payloads[idx]
            } else {
                dop_silence_payload()
            };
            // Le mot DoP est dans les 24 bits de poids fort du i32 :
            //   bits 31..24 = marqueur 0x05/0xFA, 23..8 = octets DSD, 7..0 = 0.
            // En 24-in-32 on écrit les 4 octets tels quels. En 24 packed
            // (S24_3LE) on décale d'un octet pour ne garder que [marqueur, hi, lo].
            let word = stamp_marker(p, mk) as u32;
            if bytes_per_sample == 3 {
                output_bytes.extend_from_slice(&[
                    (word >> 8) as u8,
                    (word >> 16) as u8,
                    (word >> 24) as u8,
                ]);
            } else {
                output_bytes.extend_from_slice(&word.to_le_bytes());
            }
            idx += 1;
        }
        *marker_b = !*marker_b; // le marqueur alterne à CHAQUE trame
    }
    // Ne PAS avaler l'erreur : un rejet du pilote = un period de silence.
    if let Err(e) = render_client.write_to_device(output_bytes, None) {
        static WRITE_ERRORS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = WRITE_ERRORS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if n <= 10 || n % 500 == 0 {
            log::warn!("⚠️ [DoP] write_to_device échoué #{n} : {e:?}");
        }
    }
}

/// Boucle de rendu WASAPI exclusive en mode **DoP** (DSD over PCM).
///
/// Contrairement au chemin f32, les échantillons sont déjà encodés en DoP par
/// le décodeur (marqueurs + DSD 1-bit dans des trames 24-bit). Le rôle de
/// cette boucle est de les écrire **verbatim** au DAC — **aucun** volume,
/// fade ou clipping (ça corromprait les marqueurs et le DAC perdrait le DSD).
///
/// Le volume logiciel est donc inopérant en DoP : le réglage se fait
/// physiquement sur le DAC/ampli (bit-perfect obligatoire).
pub fn run_wasapi_dop_playback<C>(
    carrier_rate: u32,
    channels: u16,
    mut consumer: C,
    preferred_device_name: Option<String>,
    ctl: DopRenderCtl,
) -> Result<(), WasapiPlayerError>
where
    C: Consumer<Item = i32>,
{
    let DopRenderCtl {
        is_paused,
        render_stop: is_stopped,
        music_frames_played: current_position_frames,
        seek_flush,
        drain_request,
        audio_started,
        started_ok,
        prime_remaining,
    } = ctl;
    // ~2 périodes de silence sans consommation après un drain/seek, pour
    // laisser le décodeur remplir le ring avant de reprendre la lecture.
    let prime_frames = (carrier_rate as usize / 50).saturating_mul(2);
    ensure_com_initialized_current_thread().map_err(WasapiPlayerError::ComInit)?;

    // ─── 1. Device + AudioClient (device sélectionné, fallback default) ───
    let enumerator = DeviceEnumerator::new()
        .map_err(|e| WasapiPlayerError::NoDevice(format!("DeviceEnumerator: {e:?}")))?;
    let device = resolve_wasapi_device(&enumerator, preferred_device_name.as_deref())
        .map_err(WasapiPlayerError::NoDevice)?;
    let mut audio_client = device
        .get_iaudioclient()
        .map_err(|e| WasapiPlayerError::NoDevice(format!("get_iaudioclient: {e:?}")))?;

    // ─── 2. WaveFormat au rate porteur DoP : essayer les 3 représentations 24-bit ───
    // La norme DoP définit une trame 24 bits logique mais pas son conditionnement
    // sur le bus : selon les DAC USB, seuls le 24-bit packed (S24_3LE) ou le
    // 24-in-32 (S24_4LE) sont acceptés. On teste donc explicitement les variantes.
    let mut chosen: Option<WaveFormat> = None;
    for (stored, valid) in DOP_WAVE_CANDIDATES {
        let fmt = WaveFormat::new(
            *stored,
            *valid,
            SampleType::Int,
            carrier_rate as usize,
            channels as usize,
            None,
        );
        if let Ok(supported) = audio_client.is_supported_exclusive_with_quirks(&fmt) {
            log::info!("🎚️ DoP : porteur {carrier_rate} Hz accepté en {valid}-in-{stored} bits");
            chosen = Some(supported);
            break;
        }
    }
    let wave_fmt = chosen.ok_or_else(|| {
        WasapiPlayerError::InitFailed(format!(
            "aucun format DoP 24-bit accepté au porteur {carrier_rate} Hz"
        ))
    })?;
    let bytes_per_frame = wave_fmt.get_blockalign() as usize;
    let bytes_per_sample = bytes_per_frame / channels as usize;

    // ─── 3. Période + init exclusive event-driven ───
    let period_hns = exclusive_period(&audio_client, &wave_fmt)?;
    let stream_mode = StreamMode::EventsExclusive { period_hns };
    audio_client
        .initialize_client(&wave_fmt, Direction::Render, stream_mode, None)
        .map_err(|e| WasapiPlayerError::InitFailed(format!(
            "initialize_client DoP (device busy ou rate {carrier_rate} rejeté): {e:?}"
        )))?;

    let event_handle = audio_client
        .set_get_eventhandle()
        .map_err(|e| WasapiPlayerError::InitFailed(format!("set_get_eventhandle: {e:?}")))?;
    let render_client = audio_client
        .get_audiorenderclient()
        .map_err(|e| WasapiPlayerError::InitFailed(format!("get_audiorenderclient: {e:?}")))?;

    // ─── 4. Buffers réutilisés + marqueur DoP unique et continu ───
    let _ = bytes_per_frame; // (info seulement — write_dop_block gère l'encodage)
    let mut interleaved: Vec<i32> = Vec::new();
    let mut output_bytes: Vec<u8> = Vec::new();
    // Compteur de marqueur DoP UNIQUE pour tout le stream (silence + musique).
    // Garantit l'alternance 0x05/0xFA ininterrompue → aucune jonction invalide.
    let mut marker_b = false;

    // ─── PRÉ-FILL AVANT start_stream (crucial anti-clic) ───
    // En WASAPI exclusive event-driven, le buffer doit être rempli AVANT
    // `start_stream`, sinon le DAC joue le contenu indéfini du buffer pendant
    // le 1er cycle → clic au lock DSD. On le remplit de silence DoP valide :
    // le DAC verrouille proprement le DSD sur ce silence dès la 1re frame.
    if let Ok(buffer_frames) = audio_client.get_available_space_in_frames() {
        let bf = buffer_frames as usize;
        if bf > 0 {
            write_dop_block(&render_client, &mut output_bytes, &[], channels as usize, &mut marker_b, bf, bytes_per_sample);
        }
    }

    let _priority = ProAudioPriority::raise();
    audio_client
        .start_stream()
        .map_err(|e| WasapiPlayerError::InitFailed(format!("start_stream: {e:?}")))?;
    started_ok.store(true, Ordering::Relaxed);

    log::info!(
        "▶️  WASAPI DoP: stream démarré (porteur {} Hz, 24-bit, {} ch, period {} ms) — DSD natif",
        carrier_rate, channels, period_hns / 10_000
    );

    // ─── Warm-up : silence DSD le temps que le DAC verrouille ───
    // Un DAC DSD se MUTE pendant qu'il acquiert le lock (jusqu'à ~1-2 s selon le
    // modèle). Si on envoie la musique tout de suite, ce début est perdu
    // (inaudible). On écrit donc du silence DSD pendant `warmup_frames` SANS
    // consommer la musique, le temps que le DAC verrouille. La musique n'est
    // consommée qu'ensuite → aucun début perdu. Pendant ce temps le compteur
    // reste figé (le thread orchestrateur garde `playback-preparing: true`
    // jusqu'à ce que `audio_started` passe à true).
    let warmup_frames: usize = (carrier_rate as f64 * WARMUP_S) as usize; // lock DAC
    let mut warmed: usize = 0;

    loop {
        if is_stopped.load(Ordering::Relaxed) {
            // Settle : ~200 ms de silence DoP AVANT de couper, pour laisser au
            // DAC le temps de quitter proprement le mode DSD (certains DAC
            // mettent plus longtemps que d'autres à revenir en mode PCM).
            let settle_target = (carrier_rate as f64 * 0.2) as usize;
            let mut settled = 0usize;
            while settled < settle_target {
                if event_handle.wait_for_event(100).is_err() {
                    break;
                }
                if let Ok(avail) = audio_client.get_available_space_in_frames() {
                    let avail = avail as usize;
                    if avail > 0 {
                        write_dop_block(&render_client, &mut output_bytes, &[], channels as usize, &mut marker_b, avail, bytes_per_sample);
                        settled += avail;
                    }
                }
            }
            log::info!("🎚️ [DoP] Settle : {settled} frames de silence avant arrêt du stream");
            break;
        }
        if event_handle.wait_for_event(100).is_err() {
            continue;
        }
        let available = match audio_client.get_available_space_in_frames() {
            Ok(n) => n as usize,
            Err(e) => {
                log::warn!("DoP get_available_space: {e:?}");
                continue;
            }
        };
        if available == 0 {
            continue;
        }
        let needed = available * channels as usize;

        // Drain (changement de piste) traité avant le warm-up : sinon le début de la piste, déjà bufferisé, était jeté.
        if drain_request.load(Ordering::Acquire) {
            let to_skip = consumer.occupied_len();
            consumer.skip(to_skip);
            drain_request.store(false, Ordering::Release);
            prime_remaining.store(prime_frames, Ordering::Relaxed);
            log::info!("🎚️ [DoP] SILENCE drain/changement de piste ({} frames jetées)", to_skip / channels as usize);
            write_dop_block(&render_client, &mut output_bytes, &[], channels as usize, &mut marker_b, available, bytes_per_sample);
            continue;
        }

        // Seek flush : drainer + silence le temps du re-remplissage.
        if seek_flush.load(Ordering::Acquire) {
            let to_skip = consumer.occupied_len();
            consumer.skip(to_skip);
            seek_flush.store(false, Ordering::Release);
            prime_remaining.store(prime_frames, Ordering::Relaxed);
            log::info!("🎚️ [DoP] SILENCE seek-flush ({} frames jetées)", to_skip / channels as usize);
            write_dop_block(&render_client, &mut output_bytes, &[], channels as usize, &mut marker_b, available, bytes_per_sample);
            continue;
        }

        // Warm-up : silence DSD tant que le DAC n'a pas verrouillé. On ne
        // consomme PAS la musique → le début n'est pas perdu. `audio_started`
        // signale la fin du warm-up (dé-fige le compteur côté frontend).
        if warmed < warmup_frames {
            write_dop_block(&render_client, &mut output_bytes, &[], channels as usize, &mut marker_b, available, bytes_per_sample);
            warmed += available;
            if warmed >= warmup_frames {
                audio_started.store(true, Ordering::Relaxed);
                log::debug!("🎚️  [DoP] Warm-up terminé ({} frames) — lecture musique", warmed);
            }
            continue;
        }

        // Amorçage : écrire du silence DoP SANS consommer le ring pendant que
        // le décodeur le remplit. Indispensable après un drain/seek, sinon le
        // premier callback tombe sur un ring vide → underrun audible.
        let prime = prime_remaining.load(Ordering::Relaxed);
        if prime > 0 {
            write_dop_block(
                &render_client,
                &mut output_bytes,
                &[],
                channels as usize,
                &mut marker_b,
                available,
                bytes_per_sample,
            );
            let left = prime.saturating_sub(available);
            prime_remaining.store(left, Ordering::Relaxed);
            continue;
        }

        // Pause : silence DoP (le DAC reste locké en DSD).
        if is_paused.load(Ordering::Relaxed) {
            write_dop_block(&render_client, &mut output_bytes, &[], channels as usize, &mut marker_b, available, bytes_per_sample);
            continue;
        }

        // Pop des payloads DoP (sans marqueur — posé ci-dessous par write_dop_block).
        interleaved.clear();
        interleaved.resize(needed, 0);
        let popped = consumer.pop_slice(&mut interleaved);
        // On aligne sur une frame complète (pop_slice peut s'arrêter au milieu).
        let popped_frames = popped / channels as usize;
        let popped_aligned = popped_frames * channels as usize;

        // Position : chaque trame porteuse = 16 samples DSD ; frames/carrier = secondes.
        if popped_frames > 0 {
            current_position_frames.fetch_add(popped_frames, Ordering::Relaxed);
        }

        // Écriture : les frames réelles + complétion silence si underrun. Le
        // marqueur est posé en continu par write_dop_block (une seule source).
        write_dop_block(
            &render_client,
            &mut output_bytes,
            &interleaved[..popped_aligned],
            channels as usize,
            &mut marker_b,
            available,
            bytes_per_sample,
        );
    }

    if let Err(e) = audio_client.stop_stream() {
        log::warn!("DoP stop_stream: {e:?}");
    }
    log::info!("⏹  WASAPI DoP: stream arrêté");
    std::thread::sleep(Duration::from_millis(50));
    Ok(())
}

/// Représentations 24-bit essayées pour le porteur DoP, dans l'ordre.
/// `is_supported_exclusive_with_quirks` ne teste PAS la variation 24-in-32 vs
/// 24 packed. Or les DAC USB n'exposent pas tous la même représentation :
/// certains ne proposent que S24_3LE, d'autres seulement 24-in-32 ou S32_LE.
const DOP_WAVE_CANDIDATES: &[(usize, usize)] = &[
    (32, 24), // S24_4LE — 24 bits dans un mot 32
    (24, 24), // S24_3LE — 24 bits packed
    (32, 32), // S32_LE — repli, le mot DoP tient sans perte
];

/// Vérifie qu'un DAC accepte le format porteur DoP (24-bit au `carrier_rate`)
/// en mode exclusive. Sert à décider DoP vs fallback DSD2PCM avant lecture.
pub fn dop_format_supported(carrier_rate: u32, channels: u16, device_name: Option<String>) -> bool {
    run_on_mta_thread(move || {
        let enumerator = DeviceEnumerator::new()
            .map_err(|e| format!("DeviceEnumerator: {e:?}"))?;
        let device = resolve_wasapi_device(&enumerator, device_name.as_deref())?;
        let audio_client = device
            .get_iaudioclient()
            .map_err(|e| format!("get_iaudioclient: {e:?}"))?;
        for (stored, valid) in DOP_WAVE_CANDIDATES {
            let fmt = WaveFormat::new(
                *stored,
                *valid,
                SampleType::Int,
                carrier_rate as usize,
                channels as usize,
                None,
            );
            if audio_client.is_supported_exclusive_with_quirks(&fmt).is_ok() {
                log::info!("🎚️ DoP : porteur {carrier_rate} Hz supporté en {valid}-in-{stored} bits");
                return Ok(true);
            }
        }
        log::warn!("🎚️ DoP : porteur {carrier_rate} Hz refusé pour toutes les représentations 24-bit");
        Ok(false)
    })
    .unwrap_or(false)
}
