use crate::entity::profile::profile::Profile;
use crate::models::profiles::*;
use crate::helper::color::hex;
use karbon_ui::intl::t;
use karbon_ui::ui::prelude::Color;

/// Couleurs de profil, assez foncées pour qu'une initiale blanche reste lisible.
pub const PALETTE: [&str; 10] = ["#22c55e", "#8b5cf6", "#0284c7", "#d97706", "#e11d48", "#6366f1", "#65a30d", "#ea580c", "#db2777", "#0d9488"];

/// Réglage : le dernier profil utilisé.
pub const LAST_PROFILE: &str = "last_profile";

/// Le profil ouvert au lancement : le dernier utilisé, sinon le profil d'origine.
pub fn opening_profile<'a>(profiles: &'a [Profile], last: Option<&str>) -> Option<&'a Profile> {
    let of = |id: i64| profiles.iter().find(|p| p.id == id);
    last.and_then(|id| id.parse().ok()).and_then(of).or_else(|| of(1)).or(profiles.first())
}

/// L'initiale du nom, en capitale ; « ? » sans nom.
pub fn initial(name: &str) -> String {
    name.trim().chars().next().map_or_else(|| "?".into(), |c| c.to_uppercase().collect())
}

/// Avatars proposés, posés sur la couleur du profil ; enregistrés `preset:<icône>` dans la
/// colonne `avatar`, à côté des images importées (chemin d'un fichier).
pub const AVATAR_PRESETS: [&str; 11] = [
    "lucide:headphones",
    "lucide:disc-3",
    "lucide:music",
    "lucide:mic",
    "lucide:piano",
    "lucide:cassette-tape",
    "lucide:speaker",
    "lucide:audio-waveform",
    "lucide:radio",
    "lucide:star",
    "lucide:moon",
];

/// Avatars des versions précédentes : plus proposés, toujours affichés.
const OLDER_PRESETS: [&str; 12] = [
    "ph:headphones-duotone",
    "ph:vinyl-record-duotone",
    "ph:guitar-duotone",
    "ph:microphone-stage-duotone",
    "ph:piano-keys-duotone",
    "ph:music-notes-duotone",
    "ph:cassette-tape-duotone",
    "ph:speaker-hifi-duotone",
    "ph:radio-duotone",
    "ph:waveform-duotone",
    "ph:equalizer-duotone",
    "ph:metronome-duotone",
];
const PRESET: &str = "preset:";

/// Pour les gabarits.
pub fn avatar_presets() -> [&'static str; 11] {
    AVATAR_PRESETS
}

/// La couleur d'un profil, transparente à `alpha` : halos et lueurs.
pub fn tint(color: &str, alpha: u8) -> Color {
    Color { alpha, ..hex(color) }
}

/// Valeur enregistrée pour l'avatar proposé de rang `i`.
pub fn preset_value(i: usize) -> Option<String> {
    AVATAR_PRESETS.get(i).map(|icon| format!("{PRESET}{icon}"))
}

/// Icône d'un avatar proposé ; `None` pour une image, aucun avatar ou une icône inconnue.
pub fn avatar_preset(avatar: &Option<String>) -> Option<&'static str> {
    let name = avatar.as_deref()?.strip_prefix(PRESET)?;
    AVATAR_PRESETS.iter().chain(OLDER_PRESETS.iter()).copied().find(|icon| *icon == name)
}

/// Chemin d'une image importée ; `None` pour un avatar proposé ou aucun avatar.
pub fn avatar_image(avatar: &Option<String>) -> Option<&String> {
    avatar.as_ref().filter(|a| !a.is_empty() && !a.starts_with(PRESET))
}

/// `profile.role === 'admin'`.
pub fn is_admin(p: &crate::entity::profile::profile::Profile) -> bool {
    matches!(p.role, crate::entity::profile::profile::ProfileRole::Admin)
}

/// Pour les gabarits.
pub fn palette() -> [&'static str; 10] {
    PALETTE
}

/// Le profil 1 (administrateur d'origine) ne se supprime pas.
pub fn can_delete(s: &ProfileScreen) -> bool {
    matches!(s.mode, ProfileMode::Edit(id) if id != 1)
}

impl ProfileScreen {
    pub fn color_hex(&self) -> &'static str {
        PALETTE[self.color.min(PALETTE.len() - 1)]
    }

    /// Le nom sous l'aperçu, « Sans nom » tant qu'il est vide.
    pub fn shown_name(&self) -> String {
        match self.name.trim() {
            "" => t("profil.unnamed"),
            name => name.to_string(),
        }
    }

    /// Le mot à taper pour supprimer (`profile.delete_word`), en minuscules.
    pub fn delete_word() -> String {
        t("profil.delete_word").to_lowercase()
    }

    pub fn delete_ready(&self) -> bool {
        self.delete_text.trim().to_lowercase() == Self::delete_word()
    }

    /// L'avertissement coupé autour du mot.
    pub fn warning() -> (String, String) {
        let w = t("profil.delete_warning");
        let mut parts = w.splitn(2, "{word}");
        (parts.next().unwrap_or_default().to_string(), parts.next().unwrap_or_default().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_images_are_told_apart() {
        let preset = preset_value(2);
        assert_eq!(avatar_preset(&preset), Some("lucide:music"));
        // Avatar d'une version précédente : toujours affiché.
        let older = Some("preset:ph:guitar-duotone".to_string());
        assert_eq!(avatar_preset(&older), Some("ph:guitar-duotone"));
        assert_eq!(avatar_image(&preset), None);
        let image = Some("/data/avatars/a.jpg".to_string());
        assert_eq!(avatar_preset(&image), None);
        assert_eq!(avatar_image(&image), image.as_ref());
        // Icône retirée d'une version suivante : ni icône ni image, les initiales.
        let unknown = Some("preset:ph:kazoo".to_string());
        assert_eq!((avatar_preset(&unknown), avatar_image(&unknown)), (None, None));
        assert_eq!(preset_value(99), None);
    }

    #[test]
    fn the_last_used_profile_opens_first() {
        let profile = |id: i64| -> Profile {
            serde_json::from_value(serde_json::json!({
                "id": id, "name": "T", "avatar": null, "color": "#22c55e", "bio": null, "role": "User",
                "is_active": true, "created_at": "2026-01-01T00:00:00Z", "updated_at": null
            }))
            .unwrap()
        };
        let all = [profile(3), profile(1), profile(2)];
        let opened = |all: &[Profile], last: Option<&str>| opening_profile(all, last).map(|p| p.id);
        assert_eq!(opened(&all, Some("2")), Some(2));
        assert_eq!(opened(&all, None), Some(1), "premier lancement");
        assert_eq!(opened(&all, Some("9")), Some(1), "profil supprimé");
        assert_eq!(opened(&all, Some("x")), Some(1));
        assert_eq!(opened(&all[..1], Some("9")), Some(3));
        assert_eq!(opened(&[], Some("1")), None);
    }

    #[test]
    fn the_initial_is_one_capital_letter() {
        assert_eq!(initial("david"), "D");
        assert_eq!(initial("  élise martin"), "É");
        assert_eq!(initial(" "), "?");
    }
}
