use crate::models::app::*;
use crate::entity::audio::audio_file::AudioFile;

/// Le lecteur : morceau chargé, position, chaîne audio.
pub struct PlayerState {
    pub path: Option<String>,
    pub audio: Option<AudioFile>,
    pub status: Status,
    pub position: f64,
    pub duration: f64,
    /// `playback-preparing` : la barre de progression est figée.
    pub preparing: bool,
    /// `playback-pipeline` : source → sortie, tel que le moteur le décrit.
    pub pipeline: Option<serde_json::Value>,
    /// Morceau relancé sur une nouvelle sortie : la position où le reprendre, une fois prêt.
    pub seek_when_ready: Option<(String, f64)>,
    /// En pause quand la sortie a changé : la reprise relance le morceau sur la nouvelle.
    pub stale_output: bool,
    /// Change à chaque pause ou reprise : périme le délai « Libérer la carte son en pause ».
    pub pause_seq: u64,
    /// Position de la reprise en cours, rendue si la sortie ne s'ouvre pas.
    pub resuming_at: Option<f64>,
    /// Volume d'avant la sourdine, rendu au clic suivant.
    pub volume_before_mute: u8,
    /// Morceau suivant annoncé au moteur (`Some(None)` : rien après) ; `None` : pas encore annoncé.
    pub announced_next: Option<Option<String>>,
    /// Dernier morceau (`queue_id` et album) et état envoyés aux contrôles multimédia du système.
    pub media_sent: Option<(Option<String>, Status)>,
    /// Dernière position envoyée aux contrôles multimédia, et quand.
    pub media_position: Option<(f64, std::time::Instant)>,
    /// Dernier morceau (`queue_id`) annoncé par une notification de bureau.
    pub notified: Option<String>,
    /// Les contrôles multimédia du système n'ont pas pu s'ouvrir : pas de nouvel essai avant
    /// que le réglage change.
    pub media_unavailable: bool,
    /// Position enregistrée en dernier pour ce morceau (une écriture toutes les 5 s).
    pub saved_position: f64,
    /// L'écoute de ce morceau a été comptée (seuil `listen_threshold`).
    pub counted: bool,
    /// L'écoute est partie vers les services d'écoute.
    pub scrobbled: bool,
    /// Début de l'écoute en cours (secondes Unix), pour les services d'écoute.
    pub listen_started_at: i64,
    /// Enchaînement sans blanc : le moteur peut encore rendre la position de l'ancien morceau.
    pub advanced_at: Option<std::time::Instant>,
    /// La reprise de session a déjà eu lieu : seule la première lecture reprend.
    pub resumed_once: bool,
    /// La radio écoutée, à la place du morceau.
    pub radio: Option<crate::models::radios::RadioNow>,
    /// Morceau fermé par la croix : le lecteur reste vide au lieu de proposer le dernier écouté.
    pub closed: bool,
    /// Boucle A-B (#129).
    pub loops: crate::models::player::LoopState,
}
