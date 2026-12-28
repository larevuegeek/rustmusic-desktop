//! Une erreur dite dans la langue choisie : le message traduit, puis le texte technique
//! d'origine en détail.

use crate::helper::error::app_error::{AppError, ErrorCode};
use karbon_ui::intl::t;

/// Longueur gardée du détail technique (une réponse HTML entière ne tient pas dans un avis).
const DETAIL_MAX: usize = 240;

impl ErrorCode {
    /// La clé de traduction du message.
    pub fn key(self) -> &'static str {
        match self {
            Self::ImportBusy => "notify.import_busy",
            Self::Busy => "errors.busy",
            Self::NotAnImage => "notify.not_an_image",
            Self::BadUrl => "errors.bad_url",
            Self::Wikipedia => "errors.wikipedia",
            Self::NotDoubtful => "errors.not_doubtful",
            Self::FolderNotFound => "errors.folder_not_found",
            Self::ServerPlaylistForeignTrack => "servers.playlist_foreign",
            Self::ServerLibraryLocalFiles => "servers.library_local_files",
            Self::LastfmExpired => "lastfm.error_expired",
            Self::LastfmNoKey => "lastfm.error_no_key",
            Self::LastfmBadKey => "lastfm.error_bad_key",
            Self::ListenbrainzTokenRefused => "scrobble.error_token_refused",
            Self::ListenbrainzNoAccount => "scrobble.error_no_account",
            Self::AdminProfile => "errors.admin_profile",
            Self::NoFolder => "errors.no_folder",
            Self::FolderNotInLibrary => "errors.folder_not_in_library",
            Self::EmptyName => "errors.empty_name",
            Self::ImageNotFound => "errors.image_not_found",
            Self::CleanupAborted => "errors.cleanup_aborted",
            Self::AmpRemoteDisabled => "errors.amp_remote_disabled",
            Self::BadPort => "errors.bad_port",
            Self::NetworkPlayersDisabled => "errors.network_players_disabled",
            Self::EmptyAddress => "errors.empty_address",
            Self::NoLibraryChosen => "errors.no_library_chosen",
            Self::NoRadio => "errors.no_radio",
            Self::NoDestination => "errors.no_destination",
            Self::NothingToMove => "errors.nothing_to_move",
            Self::AlreadyUndone => "errors.already_undone",
            Self::EmptyImage => "errors.empty_image",
            Self::NotInLibrary => "errors.not_in_library",
            Self::PlaylistNotFound => "errors.playlist_not_found",
            Self::ServerNotFound => "errors.server_not_found",
            Self::ServerDisabled => "errors.server_disabled",
            Self::SessionExpired => "errors.session_expired",
            Self::PlayerNotFound => "errors.player_not_found",
            Self::PodcastsDisabled => "errors.podcasts_disabled",
            Self::RadiosDisabled => "errors.radios_disabled",
            Self::PodcastNotFound => "errors.podcast_not_found",
            Self::EpisodeNotFound => "errors.episode_not_found",
            Self::RadioNotFound => "errors.radio_not_found",
            Self::EmptyFeed => "errors.empty_feed",
            Self::NoServerPlaylists => "errors.no_server_playlists",
            Self::TwoArtistsNeeded => "errors.two_artists_needed",
            Self::NoLyricsToSave => "errors.no_lyrics_to_save",
            Self::CueTrackReadOnly => "errors.cue_track_read_only",
            Self::CueTrackNotPlayable => "errors.cue_track_not_playable",
            Self::BatchNotFound => "errors.batch_not_found",
            Self::NotAnExport => "errors.not_an_export",
            Self::ExportTooNew => "errors.export_too_new",
            Self::BadCredentials => "errors.bad_credentials",
            Self::NotAServer => "errors.not_a_server",
            Self::ServerTooNew => "errors.server_too_new",
            Self::ServerTooOld => "errors.server_too_old",
            Self::ServerNotInstalled => "errors.server_not_installed",
            Self::CredentialsRequired => "errors.credentials_required",
            Self::UsernameRequired => "errors.username_required",
            Self::PairingRequired => "errors.pairing_required",
            Self::UserNotFound => "errors.user_not_found",
            Self::ItemNotOnServer => "errors.item_not_on_server",
            Self::NotAFeed => "errors.not_a_feed",
            Self::FeedTooLarge => "errors.feed_too_large",
            Self::NotAStream => "errors.not_a_stream",
            Self::NoPlayerChosen => "errors.no_player_chosen",
            Self::PlayerUnsupportedFormat => "errors.player_unsupported_format",
            Self::AirplayUnreachable => "errors.airplay_unreachable",
            Self::AirplayBusy => "errors.airplay_busy",
            Self::AirplayPassword => "errors.airplay_password",
            Self::AirplayRefused => "errors.airplay_refused",
            Self::AirplayLost => "errors.airplay_lost",
            Self::AirplayPairingRequired => "errors.airplay_pairing_required",
            Self::AirplayWrongCode => "errors.airplay_wrong_code",
            Self::AirplayPairingRefused => "errors.airplay_pairing_refused",
            Self::AirplayClock => "errors.airplay_clock",
            Self::NoAmp => "errors.no_amp",
            Self::ServiceBusy => "errors.service_busy",
            Self::BadId => "errors.bad_id",
            Self::TrackNotInRelease => "errors.track_not_in_release",
            Self::TooManyRules => "errors.too_many_rules",
            Self::RulesTooDeep => "errors.rules_too_deep",
            Self::RuleNeedsValue => "errors.rule_needs_value",
            Self::RuleNeedsNumber => "errors.rule_needs_number",
            Self::RuleNeedsTwoValues => "errors.rule_needs_two_values",
            Self::RankNeedsOne => "errors.rank_needs_one",
            Self::TagsUnsupportedFormat => "errors.tags_unsupported_format",
            Self::PlayerDidNotStart => "errors.player_did_not_start",
            Self::PairingCodeInvalid => "errors.pairing_code_invalid",
            Self::ServerSessionRevoked => "errors.server_session_revoked",
            Self::ServerNeedsApiKey => "errors.server_needs_api_key",
            Self::AuthMethodRefused => "errors.auth_method_refused",
            Self::AccessDenied => "errors.access_denied",
            Self::RadioStreamEnded => "errors.radio_stream_ended",
            Self::ProxyHeaderName => "errors.proxy_header_name",
            Self::ProxyHeaderValue => "errors.proxy_header_value",
            Self::ProxyHeaderReserved => "errors.proxy_header_reserved",
            Self::ProxyHeaderDuplicate => "errors.proxy_header_duplicate",
            Self::ProxyHeadersTooMany => "errors.proxy_headers_too_many",
            Self::ProxyHeadersNeedHttps => "errors.proxy_headers_need_https",
            Self::ProxyRedirectRefused => "errors.proxy_redirect_refused",
        }
    }
}

/// Clés des messages par famille.
pub(crate) const FAMILY_KEYS: [&str; 6] = ["errors.network", "errors.database", "errors.file_not_found", "errors.file_denied", "errors.file", "errors.generic"];

impl AppError {
    /// Le message dans la langue choisie.
    pub fn message(&self) -> String {
        let key = match self {
            Self::Code(c) => c.key(),
            Self::Network(_) => FAMILY_KEYS[0],
            Self::Database(_) => FAMILY_KEYS[1],
            Self::File(std::io::ErrorKind::NotFound, _) => FAMILY_KEYS[2],
            Self::File(std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem, _) => FAMILY_KEYS[3],
            Self::File(..) => FAMILY_KEYS[4],
            Self::Text(_) => FAMILY_KEYS[5],
        };
        t(key)
    }

    /// Le texte technique d'origine, tronqué ; rien pour un code connu.
    pub fn detail(&self) -> Option<String> {
        let text = match self {
            Self::Code(_) => return None,
            Self::Network(t) | Self::Database(t) | Self::File(_, t) | Self::Text(t) => t.trim(),
        };
        if text.is_empty() {
            return None;
        }
        Some(match text.char_indices().nth(DETAIL_MAX) {
            Some((i, _)) => format!("{}…", &text[..i]),
            None => text.to_string(),
        })
    }

    /// Message et détail sur une ligne, pour un champ d'erreur.
    pub fn full(&self) -> String {
        match self.detail() {
            Some(d) => format!("{} ({d})", self.message()),
            None => self.message(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup<'a>(root: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        key.split('.').try_fold(root, |v, part| v.get(part))
    }

    /// Chaque message d'erreur existe dans les sept langues.
    #[test]
    fn every_error_key_is_translated_in_every_language() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/translations");
        let keys: Vec<&str> = ErrorCode::ALL.iter().map(|c| c.key()).chain(FAMILY_KEYS).collect();
        for lang in ["fr", "en", "de", "es", "it", "zh", "ru"] {
            let text = std::fs::read_to_string(dir.join(format!("{lang}.json"))).unwrap();
            let root: serde_json::Value = serde_json::from_str(&text).unwrap();
            let missing: Vec<_> = keys.iter().filter(|k| lookup(&root, k).and_then(|v| v.as_str()).is_none_or(|s| s.trim().is_empty())).collect();
            assert!(missing.is_empty(), "{lang} : clés absentes {missing:?}");
        }
    }

    #[test]
    fn a_known_code_has_no_detail_and_a_long_text_is_cut() {
        assert_eq!(AppError::Code(ErrorCode::ImportBusy).detail(), None);
        assert_eq!(AppError::Network(String::new()).detail(), None);
        let long = AppError::Text("x".repeat(500)).detail().unwrap();
        assert_eq!(long.chars().count(), DETAIL_MAX + 1);
    }
}
