use crate::models::player::*;

/// Ce qu'affiche le volet de la file d'attente (`queue/QueuePanel.ui`), textes déjà mis
/// en forme.
pub struct QueuePanelView {
    /// La lecture est en cours (égaliseur de la carte En cours).
    pub playing: bool,
    /// En pause : icône pause sur la carte du morceau en cours.
    pub paused: bool,
    /// « 12 titres ».
    pub count: String,
    /// La file contient des titres (bouton « Vider »).
    pub has_tracks: bool,
    pub past: QueuePastView<QueueRowView>,
    pub now_playing: Option<QueueNowPlayingView>,
    /// « 11 à venir », absent quand rien ne suit le morceau en cours.
    pub upcoming_count: Option<String>,
    pub upcoming: Vec<QueueRowView>,
    /// Titres à venir en tout et rang du premier bâti (grille fenêtrée).
    pub total: usize,
    pub shown_from: usize,
}
