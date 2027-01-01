pub mod audio_player {
    pub mod audio_player;
    pub mod audio_quality;
    pub mod audio_utils;
    pub mod codecs;
    pub mod passage;
    pub mod passage_file;
    pub mod pipeline_info;
    pub mod preload;
    pub mod replay_gain;
    pub mod sample_store;
    pub mod startup_timer;
    pub mod time_stretch;
    pub mod track_loop;
    // WASAPI exclusive mode — Windows only. Sur les autres OS le module est
    // entièrement skipped grâce au `#![cfg(target_os = "windows")]` interne.
    #[cfg(target_os = "windows")]
    pub mod audio_output_wasapi;
    // Backends de sortie audio abstraits derrière le trait `AudioOutput`.
    pub mod output;
}

pub mod audio_format {
    pub mod length;
    pub mod open;
    pub mod patched_source;
}

pub mod audio_analyser {
    pub mod audio_analyser;
    pub mod loop_tags;
    pub mod rating_tag;
}

pub mod settings_manager {
    pub mod settings_manager;
}

pub mod audio_lyrics {
    pub mod embedded;
    pub mod local_lyrics;
    pub mod lrclib_client;
    pub mod print_page;
    pub mod sidecar;
}

pub mod audio_metadata {
    pub mod extractor {
        pub mod extractor;
        pub mod error;
        pub mod format_sniffer;
    }
    pub mod file_format {
        pub mod dff;
        pub mod dsf;
    }
    #[cfg(test)]
    pub mod test_mp3;
    pub mod tag_format {
        pub mod id3v2;
        pub mod revisions;
    }
    // Miroir en écriture de `extractor` : voir `injector/injector.rs`.
    pub mod injector {
        pub mod atomic_write;
        pub mod dff_container;
        pub mod dsf_container;
        pub mod edit;
        pub mod flac_container;
        pub mod id3v2_writer;
        pub mod image_prep;
        pub mod injector;
        pub mod mp3_container;
        pub mod mp4_container;
        pub mod tail_tags;
    }
}

pub mod audio_decoder {
    pub mod error;
    pub mod dsd {
        pub mod dsd_container;
        pub mod dsd_converter;
        pub mod dsd_loop;
        pub mod dsd_passage;
        pub mod dsd_remodulator;
        pub mod dsd_player;
        pub mod dff_decoder;
        pub mod dsf_decoder;
        pub mod dop_encoder;
    }
}

pub mod audio_resampler {
    pub mod resampler;
}

pub mod metadata_source {
    pub mod deezer;
    pub mod matching;
    pub mod model;
    pub mod musicbrainz;
}

pub mod batch {
    pub mod runner;
}

pub mod tag_audit {
    pub mod albums;
    pub mod audit;
    #[cfg(test)]
    mod tests;
}

pub mod tag_clean {
    pub mod rules;
}

pub mod tag_guess {
    pub mod guess;
    #[cfg(test)]
    mod tests;
}

pub mod tag_pattern {
    pub mod pattern;
    pub mod planner;
    pub mod sanitize;
}

pub mod dlna_server {
    pub mod server;
    pub mod config;
    pub mod error;
    pub mod xml;
    pub mod soap;
    pub mod net;
    pub mod ssdp {
        pub mod advertiser;
        pub mod listener;
    }
    pub mod http {
        pub mod router;
        pub mod description;
        pub mod control;
        pub mod media;
    }
    pub mod content_directory {
        pub mod browse;
        pub mod didl;
        pub mod object_id;
    }
    pub mod library {
        pub mod provider;
        pub mod sqlite_provider;
    }
}
/// Lecture sur un lecteur réseau (UPnP/DLNA) : RustMusic pilote l'appareil et lui sert les fichiers.
pub mod network_player {
    /// AirPlay 1 (RAOP) : RustMusic décode et envoie le son à l'appareil.
    pub mod airplay {
        pub mod alac;
        pub mod crypto;
        pub mod device;
        pub mod mdns;
        pub mod rtsp;
        pub mod sender;
    }
    pub mod control;
    pub mod didl;
    pub mod discovery;
    pub mod formats;
    pub mod interfaces;
    pub mod media;
    mod pcm_source;
    pub mod session;
    pub mod sonos;
    pub mod wav_stream;
}
/// Télécommande d'ampli (Onkyo/Pioneer/Integra, Denon/Marantz, Yamaha) : pilotage par le réseau.
pub mod amp_remote {
    pub mod denon;
    pub mod discovery;
    pub mod model;
    pub mod onkyo;
    pub mod session;
    pub mod yamaha;
}
/// Podcasts : flux RSS, annuaires, téléchargement.
pub mod podcast {
    pub mod directory;
    pub mod download;
    pub mod feed;
    pub mod chapters;
    pub mod opml;
    pub mod fetch;
}
/// Radios : annuaire Radio Browser, adresses de flux.
pub mod radio {
    pub mod directory;
    pub mod hls;
    pub mod live;
    pub mod stream;
}
/// Serveurs Jellyfin : bibliothèques distantes.
pub mod jellyfin {
    pub mod catalog;
    pub mod client;
    pub mod playback_session;
}
pub mod remote;
/// Serveurs DLNA du réseau (UPnP ContentDirectory) comme bibliothèques distantes.
pub mod dlna_client {
    pub mod catalog;
    pub mod client;
}
/// RustMusic Server (API native) : appairage, bibliothèques, écoute et hors ligne.
pub mod rustmusic {
    pub mod catalog;
    pub mod client;
    pub mod discovery;
}
/// Serveurs OpenSubsonic (Navidrome…) : bibliothèques distantes.
pub mod subsonic {
    pub mod catalog;
    pub mod client;
    pub mod lyrics;
    pub mod stream;
}
pub mod album_split;
pub mod cue;
/// Listes de lecture en fichier (.m3u, .m3u8).
pub mod playlist {
    pub mod m3u;
    pub mod xspf;
    #[cfg(test)]
    mod xspf_tests;
}
/// Suivi d'écoute en ligne (ListenBrainz, Last.fm).
pub mod scrobble {
    pub mod lastfm;
    pub mod listenbrainz;
}
pub mod smart_playlist;
/// Intégration au système : lancement, fenêtre, rendu, veille, contrôles média, bac à
/// sable Flatpak, partages réseau.
pub mod system {
    pub mod autostart;
    pub mod clipboard;
    pub mod crash_report;
    pub mod desktop_notification;
    pub mod detect;
    #[cfg(target_os = "linux")]
    pub mod fontconfig_cache;
    pub mod gpu_sentinel;
    pub mod launch_args;
    pub mod media_controls;
    pub mod program;
    pub mod remount;
    pub mod eco_mode;
    pub mod external;
    pub mod render_mode;
    pub mod sandbox;
    pub mod sleep;
    pub mod startup_report;
    pub mod system_language;
    pub mod window_geometry;
}
