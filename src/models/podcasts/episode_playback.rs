use crate::core::podcast::chapters::Chapter;

/// L'épisode de podcast en cours de lecture : ses chapitres, sa vitesse.
#[derive(Debug, Clone, Default)]
pub struct EpisodePlayback {
    /// Le chemin de l'épisode ; `None` hors épisode.
    pub path: Option<String>,
    pub chapters: Vec<Chapter>,
    /// Vitesse retenue pour l'émission ; `None` tant qu'elle n'est pas lue.
    pub speed: Option<f32>,
}
