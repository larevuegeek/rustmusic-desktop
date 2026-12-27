// Dev-only browser mock for Tauri IPC when running in a standard browser (e.g. Brave at localhost:1420).
// Stripped completely from production builds via `import.meta.env.DEV` and bypassed inside Tauri.

function makeCoverSvg(bgA: string, bgB: string, accent: string, label: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 320"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="${bgA}"/><stop offset="100%" stop-color="${bgB}"/></linearGradient></defs><rect width="320" height="320" fill="url(#g)"/><circle cx="160" cy="160" r="102" fill="none" stroke="${accent}" stroke-opacity="0.35" stroke-width="1.5"/><circle cx="160" cy="160" r="68" fill="none" stroke="${accent}" stroke-opacity="0.7" stroke-width="2"/><circle cx="160" cy="160" r="22" fill="${accent}"/><circle cx="160" cy="160" r="7" fill="${bgA}"/><text x="24" y="290" fill="#F1F0EC" fill-opacity="0.75" font-family="sans-serif" font-size="14" font-weight="700">${label}</text></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

if (import.meta.env.DEV && typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window)) {
  const COVERS = {
    obsidian: makeCoverSvg("#264A73", "#8E6342", "#F0CFA0", "FLAC · 24/192"),
    chamber: makeCoverSvg("#7E3614", "#D98A36", "#FFE39C", "DSD128"),
    arctic: makeCoverSvg("#125E66", "#3E8FA8", "#C8E0F0", "WAV · 24/96"),
    champagne: makeCoverSvg("#6B2440", "#B84C65", "#F5D2A4", "FLAC · 24/88.2"),
    bairan: makeCoverSvg("#B5936B", "#8E2B2B", "#F5E4C8", "FLAC · 24/48"),
  };

  const NOW = "2026-01-15T18:00:00Z";

  const PROFILE = {
    id: 1,
    name: "Audiophile",
    avatar: null,
    color: "#C9A779",
    bio: "Studio Master Listener",
    role: "admin",
    is_active: true,
    created_at: NOW,
    updated_at: null,
  };

  const LIBRARY = {
    id: 1,
    profil_id: 1,
    name: "Studio Masters",
    description: "Hi-Res FLAC & DSD Reference Library",
    cover: null,
    position: 0,
    total_tracks: 10,
    total_albums: 5,
    total_artists: 5,
    is_default: true,
    created_at: NOW,
    updated_at: null,
    server_id: null,
    server_name: null,
  };

  const ALBUMS = [
    {
      id: "alb-1",
      library_id: 1,
      title: "Nocturne in Obsidian",
      title_normalized: "nocturne in obsidian",
      album_type: "album",
      musicbrainz_id: null,
      artist_id: "art-1",
      artist: "Miles Sterling Quartet",
      year: 2024,
      genre: "Jazz",
      cover_url: COVERS.obsidian,
      total_tracks: 3,
      total_duration: 560,
      notes: null,
      participation: false,
      max_bits: 24,
      max_sample_rate: 192000,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "alb-2",
      library_id: 1,
      title: "Chamber Works IV",
      title_normalized: "chamber works iv",
      album_type: "album",
      musicbrainz_id: null,
      artist_id: "art-2",
      artist: "Clara Lindqvist",
      year: 2025,
      genre: "Classical",
      cover_url: COVERS.chamber,
      total_tracks: 2,
      total_duration: 654,
      notes: null,
      participation: false,
      max_bits: 1,
      max_sample_rate: 5644800,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "alb-3",
      library_id: 1,
      title: "Arctic Telemetry",
      title_normalized: "arctic telemetry",
      album_type: "album",
      musicbrainz_id: null,
      artist_id: "art-3",
      artist: "Nordic Tape Ensemble",
      year: 2023,
      genre: "Ambient",
      cover_url: COVERS.arctic,
      total_tracks: 2,
      total_duration: 259,
      notes: null,
      participation: false,
      max_bits: 24,
      max_sample_rate: 96000,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "alb-4",
      library_id: 1,
      title: "The Champagne Sessions",
      title_normalized: "the champagne sessions",
      album_type: "album",
      musicbrainz_id: null,
      artist_id: "art-4",
      artist: "Soraia & The Analog Trio",
      year: 2026,
      genre: "Electronic",
      cover_url: COVERS.champagne,
      total_tracks: 2,
      total_duration: 261,
      notes: null,
      participation: false,
      max_bits: 24,
      max_sample_rate: 88200,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "alb-5",
      library_id: 1,
      title: "Bairan",
      title_normalized: "bairan",
      album_type: "single",
      musicbrainz_id: null,
      artist_id: "art-5",
      artist: "Banjaare",
      year: 2025,
      genre: "Haryanvi",
      cover_url: COVERS.bairan,
      total_tracks: 1,
      total_duration: 214,
      notes: null,
      participation: false,
      max_bits: 24,
      max_sample_rate: 48000,
      created_at: NOW,
      updated_at: NOW,
    },
  ];

  const TRACKS = [
    {
      id: "trk-1",
      path: "/music/Miles Sterling Quartet/Nocturne in Obsidian/01 - Velvet Smoke.flac",
      filename: "01 - Velvet Smoke.flac",
      extension: "flac",
      size: 118400000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Velvet Smoke (Master Take)",
      title_normalized: "velvet smoke master take",
      artist_id: "art-1",
      library_artist_id: "art-1",
      album_id: "alb-1",
      artist: "Miles Sterling Quartet",
      album: "Nocturne in Obsidian",
      album_artist: "Miles Sterling Quartet",
      year: "2024",
      genre: "Jazz",
      track_number: 1,
      disc_number: 1,
      duration: 284,
      bitrate: 4608,
      bits_per_sample: 24,
      sample_rate: 192000,
      channels: 2,
      audio_format: "FLAC",
      mime_type: "audio/flac",
      file_size: 118400000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.obsidian,
      last_scanned_at: NOW,
      play_count: 14,
      last_played_at: NOW,
      rating: 5,
      favorite: true,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-2",
      path: "/music/Miles Sterling Quartet/Nocturne in Obsidian/02 - Blue After Midnight.flac",
      filename: "02 - Blue After Midnight.flac",
      extension: "flac",
      size: 112200000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Blue After Midnight",
      title_normalized: "blue after midnight",
      artist_id: "art-1",
      library_artist_id: "art-1",
      album_id: "alb-1",
      artist: "Miles Sterling Quartet",
      album: "Nocturne in Obsidian",
      album_artist: "Miles Sterling Quartet",
      year: "2024",
      genre: "Jazz",
      track_number: 2,
      disc_number: 1,
      duration: 276,
      bitrate: 4608,
      bits_per_sample: 24,
      sample_rate: 192000,
      channels: 2,
      audio_format: "FLAC",
      mime_type: "audio/flac",
      file_size: 112200000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.obsidian,
      last_scanned_at: NOW,
      play_count: 9,
      last_played_at: NOW,
      rating: 4.5,
      favorite: false,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-3",
      path: "/music/Clara Lindqvist/Chamber Works IV/01 - Prelude for Cello.dsf",
      filename: "01 - Prelude for Cello.dsf",
      extension: "dsf",
      size: 164000000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Prelude for Cello & Glass",
      title_normalized: "prelude for cello and glass",
      artist_id: "art-2",
      library_artist_id: "art-2",
      album_id: "alb-2",
      artist: "Clara Lindqvist",
      album: "Chamber Works IV",
      album_artist: "Clara Lindqvist",
      year: "2025",
      genre: "Classical",
      track_number: 1,
      disc_number: 1,
      duration: 342,
      bitrate: 5644,
      bits_per_sample: 1,
      sample_rate: 5644800,
      channels: 2,
      audio_format: "DSD128",
      mime_type: "audio/dsf",
      file_size: 164000000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.chamber,
      last_scanned_at: NOW,
      play_count: 11,
      last_played_at: NOW,
      rating: 5,
      favorite: true,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-4",
      path: "/music/Nordic Tape Ensemble/Arctic Telemetry/01 - Subzero Horizon.wav",
      filename: "01 - Subzero Horizon.wav",
      extension: "wav",
      size: 94000000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Subzero Horizon",
      title_normalized: "subzero horizon",
      artist_id: "art-3",
      library_artist_id: "art-3",
      album_id: "alb-3",
      artist: "Nordic Tape Ensemble",
      album: "Arctic Telemetry",
      album_artist: "Nordic Tape Ensemble",
      year: "2023",
      genre: "Ambient",
      track_number: 1,
      disc_number: 1,
      duration: 259,
      bitrate: 4608,
      bits_per_sample: 24,
      sample_rate: 96000,
      channels: 2,
      audio_format: "WAV",
      mime_type: "audio/wav",
      file_size: 94000000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.arctic,
      last_scanned_at: NOW,
      play_count: 0,
      last_played_at: NOW,
      rating: 4,
      favorite: false,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-5",
      path: "/music/Soraia/The Champagne Sessions/01 - Golden Ratio Blues.flac",
      filename: "01 - Golden Ratio Blues.flac",
      extension: "flac",
      size: 88000000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Golden Ratio Blues",
      title_normalized: "golden ratio blues",
      artist_id: "art-4",
      library_artist_id: "art-4",
      album_id: "alb-4",
      artist: "Soraia & The Analog Trio",
      album: "The Champagne Sessions",
      album_artist: "Soraia & The Analog Trio",
      year: "2026",
      genre: "Electronic",
      track_number: 1,
      disc_number: 1,
      duration: 261,
      bitrate: 2822,
      bits_per_sample: 24,
      sample_rate: 88200,
      channels: 2,
      audio_format: "FLAC",
      mime_type: "audio/flac",
      file_size: 88000000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.champagne,
      last_scanned_at: NOW,
      play_count: 3,
      last_played_at: NOW,
      rating: 4.5,
      favorite: true,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-6",
      path: "/music/Miles Sterling Quartet/Nocturne in Obsidian/03 - Brass & Raindrops.flac",
      filename: "03 - Brass & Raindrops.flac",
      extension: "flac",
      size: 109600000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Brass & Raindrops",
      title_normalized: "brass and raindrops",
      artist_id: "art-1",
      library_artist_id: "art-1",
      album_id: "alb-1",
      artist: "Miles Sterling Quartet",
      album: "Nocturne in Obsidian",
      album_artist: "Miles Sterling Quartet",
      year: "2024",
      genre: "Jazz",
      track_number: 3,
      disc_number: 1,
      duration: 248,
      bitrate: 4608,
      bits_per_sample: 24,
      sample_rate: 192000,
      channels: 2,
      audio_format: "FLAC",
      mime_type: "audio/flac",
      file_size: 109600000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.obsidian,
      last_scanned_at: NOW,
      play_count: 7,
      last_played_at: NOW,
      rating: 4.5,
      favorite: true,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-7",
      path: "/music/Clara Lindqvist/Chamber Works IV/02 - Silver Etude in E Minor.dsf",
      filename: "02 - Silver Etude in E Minor.dsf",
      extension: "dsf",
      size: 152000000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Silver Etude in E Minor",
      title_normalized: "silver etude in e minor",
      artist_id: "art-2",
      library_artist_id: "art-2",
      album_id: "alb-2",
      artist: "Clara Lindqvist",
      album: "Chamber Works IV",
      album_artist: "Clara Lindqvist",
      year: "2025",
      genre: "Classical",
      track_number: 2,
      disc_number: 1,
      duration: 312,
      bitrate: 5644,
      bits_per_sample: 1,
      sample_rate: 5644800,
      channels: 2,
      audio_format: "DSD128",
      mime_type: "audio/dsf",
      file_size: 152000000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.chamber,
      last_scanned_at: NOW,
      play_count: 8,
      last_played_at: NOW,
      rating: 5,
      favorite: false,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-8",
      path: "/music/Nordic Tape Ensemble/Arctic Telemetry/02 - Driftwood Signal.wav",
      filename: "02 - Driftwood Signal.wav",
      extension: "wav",
      size: 89000000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Driftwood Signal",
      title_normalized: "driftwood signal",
      artist_id: "art-3",
      library_artist_id: "art-3",
      album_id: "alb-3",
      artist: "Nordic Tape Ensemble",
      album: "Arctic Telemetry",
      album_artist: "Nordic Tape Ensemble",
      year: "2023",
      genre: "Ambient",
      track_number: 2,
      disc_number: 1,
      duration: 234,
      bitrate: 4608,
      bits_per_sample: 24,
      sample_rate: 96000,
      channels: 2,
      audio_format: "WAV",
      mime_type: "audio/wav",
      file_size: 89000000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.arctic,
      last_scanned_at: NOW,
      play_count: 0,
      last_played_at: NOW,
      rating: 4,
      favorite: false,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-9",
      path: "/music/Soraia/The Champagne Sessions/02 - Warm Tape Saturation.flac",
      filename: "02 - Warm Tape Saturation.flac",
      extension: "flac",
      size: 92400000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Warm Tape Saturation",
      title_normalized: "warm tape saturation",
      artist_id: "art-4",
      library_artist_id: "art-4",
      album_id: "alb-4",
      artist: "Soraia & The Analog Trio",
      album: "The Champagne Sessions",
      album_artist: "Soraia & The Analog Trio",
      year: "2026",
      genre: "Electronic",
      track_number: 2,
      disc_number: 1,
      duration: 295,
      bitrate: 2822,
      bits_per_sample: 24,
      sample_rate: 88200,
      channels: 2,
      audio_format: "FLAC",
      mime_type: "audio/flac",
      file_size: 92400000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.champagne,
      last_scanned_at: NOW,
      play_count: 6,
      last_played_at: NOW,
      rating: 5,
      favorite: true,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: "trk-10",
      path: "/music/Banjaare/Bairan/01 - Bairan.flac",
      filename: "01 - Bairan.flac",
      extension: "flac",
      size: 62400000,
      status: "ok",
      is_available: true,
      error_message: null,
      title: "Bairan",
      title_normalized: "bairan",
      artist_id: "art-5",
      library_artist_id: "art-5",
      album_id: "alb-5",
      artist: "Banjaare",
      album: "Bairan",
      album_artist: "Banjaare",
      year: "2025",
      genre: "Haryanvi",
      track_number: 1,
      disc_number: 1,
      duration: 214,
      bitrate: 2304,
      bits_per_sample: 24,
      sample_rate: 48000,
      channels: 2,
      audio_format: "FLAC",
      mime_type: "audio/flac",
      file_size: 62400000,
      extra_tags: null,
      tags: null,
      thumbnail_path: COVERS.bairan,
      last_scanned_at: NOW,
      play_count: 18,
      last_played_at: NOW,
      rating: 5,
      favorite: true,
      created_at: NOW,
      updated_at: NOW,
    },
  ];

  const ARTISTS = ALBUMS.map((a, i) => ({
    id: a.artist_id!,
    library_id: 1,
    name: a.artist!,
    name_normalized: a.artist!.toLowerCase(),
    cover_url: a.cover_url,
    total_albums: 1,
    total_tracks: i === 0 ? 3 : 2,
    created_at: NOW,
    updated_at: NOW,
  }));

  const settingsState: Record<string, string> = {
    language: "en",
    theme: "dark",
    contrast: "normal",
    visual_effects: "full",
    wasapi_exclusive: "true",
    show_open_buttons: "true",
    show_liked_in_playlists: "true",
    show_recent_in_playlists: "true",
    show_liked_in_home: "true",
    show_recent_in_home: "true",
    library_tabs_position: "sidebar",
    show_favorites: "true",
  };

  let mockVolume = 78;
  let mockTrackPath = TRACKS[0].path;
  let mockPosition = 0;
  let mockPlaying = false;
  let mockPlayAnchorMs = 0;
  let mockSpeed = 1;
  let queueState = {
    currentIndex: 0,
    isShuffled: false,
    repeatMode: "off" as "off" | "one" | "all",
    tracks: TRACKS.map((t, position) => ({
      queueId: `q-${t.id}`,
      profilId: 1,
      path: t.path,
      title: t.title,
      artist: t.artist ?? undefined,
      duration: t.duration ?? undefined,
      cover: t.thumbnail_path ?? undefined,
      position,
    })),
  };

  const callbacks = new Map<number, { fn: (payload: unknown) => void; once: boolean }>();
  const eventListeners = new Map<string, Set<number>>();
  let nextCbId = 1;

  function emitMockEvent(event: string, payload: unknown) {
    const ids = eventListeners.get(event);
    if (!ids) return;
    for (const id of ids) {
      const entry = callbacks.get(id);
      if (entry) entry.fn({ event, id, payload });
    }
  }

  function makeAudioFile(path?: string) {
    const t = TRACKS.find((item) => item.path === path) ?? TRACKS[0];
    return {
      path: t.path,
      audio_format: t.audio_format ?? "FLAC",
      mime_type: t.mime_type ?? "audio/flac",
      file_size: t.file_size ?? 118400000,
      duration: t.duration ?? 284,
      bitrate: t.bitrate ?? 4608,
      bits_per_sample: t.bits_per_sample ?? 24,
      sample_rate: t.sample_rate ?? 192000,
      padding: false,
      channel: 2,
      mode_extension: false,
      is_vbr: false,
      version: "1.0",
      layer: "",
      is_protected_by_crc: false,
      tags: {
        title: t.title,
        artist: t.artist ?? "Unknown Artist",
        album: t.album ?? "Unknown Album",
        album_artist: t.album_artist ?? t.artist ?? undefined,
        year: t.year ?? "2024",
        genre: t.genre ?? "Jazz",
        track_number: t.track_number ?? 1,
        disc_number: t.disc_number ?? 1,
        duration: t.duration ?? 284,
        attached_images: t.thumbnail_path
          ? [{ mime_type: "image/svg+xml", image_src: t.thumbnail_path }]
          : [],
      },
    };
  }

  function makePipeline(path?: string) {
    const t = TRACKS.find((item) => item.path === path) ?? TRACKS[0];
    return {
      source_format: t.audio_format ?? "FLAC",
      source_sample_rate: t.sample_rate ?? 192000,
      source_bits: t.bits_per_sample ?? 24,
      source_channels: 2,
      intermediate_pcm_rate: null,
      dsd_filter_taps: null,
      dsd_decimation: null,
      output_sample_rate: t.sample_rate ?? 192000,
      output_channels: 2,
      device_name: "Chord Mojo 2 (USB DAC)",
      resampler_active: false,
      quality_profile: "high",
      backend: "WASAPI exclusive",
      bit_perfect: true,
      repli: null,
    };
  }

  const playlists = [
    {
      id: 1,
      profil_id: 1,
      library_id: 1,
      name: "Late Night Masters",
      description: "Warm analog & studio masters",
      color: "#C9A779",
      icon: "mynaui:music",
      cover: COVERS.obsidian,
      track_count: 3,
      duration: 836,
      position: 0,
      is_smart: false,
      is_mix: false,
      pinned: true,
      source_id: 0,
      created_at: NOW,
      updated_at: NOW,
    },
    {
      id: 2,
      profil_id: 1,
      library_id: 1,
      name: "Reference DAC Test",
      description: "24-bit & DSD showcase",
      color: "#A7B7C9",
      icon: "mynaui:sparkles",
      cover: COVERS.chamber,
      track_count: 2,
      duration: 601,
      position: 1,
      is_smart: false,
      is_mix: false,
      pinned: true,
      source_id: 0,
      created_at: NOW,
      updated_at: NOW,
    },
  ];

  async function mockInvoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
    if (cmd === "plugin:event|listen") {
      const event = String(args.event ?? "");
      const handlerId = Number(args.handler ?? 0);
      if (!eventListeners.has(event)) eventListeners.set(event, new Set());
      eventListeners.get(event)!.add(handlerId);
      if (event === "playback-pipeline") {
        setTimeout(() => emitMockEvent("playback-pipeline", makePipeline()), 50);
      }
      return handlerId;
    }
    if (cmd === "plugin:event|unlisten") {
      const event = String(args.event ?? "");
      const eventId = Number(args.eventId ?? 0);
      eventListeners.get(event)?.delete(eventId);
      return null;
    }
    if (cmd.startsWith("plugin:window|")) {
      if (cmd.endsWith("is_maximized") || cmd.endsWith("is_fullscreen")) return false;
      if (cmd.endsWith("inner_size") || cmd.endsWith("outer_size")) return { width: 1440, height: 900 };
      if (cmd.endsWith("scale_factor")) return 1;
      return null;
    }
    if (cmd === "plugin:autostart|is_enabled") return false;
    if (cmd === "plugin:notification|is_permission_granted") return false;
    if (cmd === "plugin:updater|check") return null;

    switch (cmd) {
      case "get_platform_features":
        return { flatpak: false, exclusive: true };
      case "get_all_settings":
        return { ...settingsState };
      case "set_setting":
        if (typeof args.key === "string" && typeof args.value === "string") {
          settingsState[args.key] = args.value;
        }
        return null;
      case "get_all_profiles":
        return [PROFILE];
      case "get_libraries":
        return [LIBRARY];
      case "get_library":
        return LIBRARY;
      case "get_library_stats":
        return {
          total_tracks: TRACKS.length,
          total_albums: ALBUMS.length,
          total_artists: ARTISTS.length,
          total_genres: 4,
          total_duration_sec: 1422,
          total_size_bytes: 576600000,
          avg_bitrate: 4458,
          total_play_count: 42,
          quality_hires: 5,
          quality_lossless: 0,
          quality_lossy: 0,
          formats: [
            { name: "FLAC", count: 3 },
            { name: "DSD128", count: 1 },
            { name: "WAV", count: 1 },
          ],
          top_genres: [
            { name: "Jazz", count: 2 },
            { name: "Classical", count: 1 },
            { name: "Ambient", count: 1 },
            { name: "Electronic", count: 1 },
          ],
          top_artists: ARTISTS.map((a) => ({ name: a.name, count: a.total_tracks })),
          top_played: TRACKS.slice(0, 3).map((t) => ({
            title: t.title,
            artist: t.artist ?? "",
            play_count: t.play_count,
            thumbnail_path: t.thumbnail_path,
          })),
        };
      case "get_albums":
        return ALBUMS;
      case "get_album": {
        const alb = ALBUMS.find((a) => a.id === args.libraryAlbumId) ?? ALBUMS[0];
        return { ...alb, description: null, label: "Sonora Mastering", tracks: TRACKS.filter((t) => t.album_id === alb.id) };
      }
      case "get_tracks_by_album":
        return TRACKS.filter((t) => t.album_id === args.libraryAlbumId);
      case "get_tracks_paginated":
        return { tracks: TRACKS, total: TRACKS.length };
      case "get_tracks":
      case "get_library_tracks":
      case "get_mix_tracks":
        return TRACKS;
      case "get_artists":
        return ARTISTS;
      case "get_artist":
        return ARTISTS.find((a) => a.id === args.libraryArtistId) ?? ARTISTS[0];
      case "get_genres":
        return [
          { name: "Jazz", total_albums: 1, total_tracks: 2, covers: [COVERS.obsidian], top_artists: ["Miles Sterling Quartet"], last_played_at: NOW },
          { name: "Classical", total_albums: 1, total_tracks: 1, covers: [COVERS.chamber], top_artists: ["Clara Lindqvist"], last_played_at: NOW },
          { name: "Ambient", total_albums: 1, total_tracks: 1, covers: [COVERS.arctic], top_artists: ["Nordic Tape Ensemble"], last_played_at: NOW },
          { name: "Electronic", total_albums: 1, total_tracks: 1, covers: [COVERS.champagne], top_artists: ["Soraia & The Analog Trio"], last_played_at: NOW },
        ];
      case "get_mix_genres":
        return [
          { nom: "Jazz", titres: 14, artistes: 4 },
          { nom: "Classical", titres: 10, artistes: 3 },
          { nom: "Ambient", titres: 12, artistes: 3 },
          { nom: "Electronic", titres: 11, artistes: 3 },
        ];
      case "get_playlists":
        return playlists;
      case "get_library_pins":
        return [
          { kind: "album", id: "alb-1", title: "Nocturne in Obsidian", subtitle: "Miles Sterling Quartet", cover: COVERS.obsidian },
          { kind: "artist", id: "art-2", title: "Clara Lindqvist", subtitle: "1 album", cover: COVERS.chamber },
        ];
      case "get_recent_files":
        return TRACKS.slice(0, 3).map((t, idx) => ({
          id: idx + 1,
          library_cache_id: idx + 1,
          path: t.path,
          last_played_at: NOW,
          last_position: idx === 0 ? mockPosition : 0,
          play_count: t.play_count,
          cache_id: idx + 1,
          cache_path: t.path,
          title: t.title,
          artist: t.artist,
          album: t.album,
          album_artist: t.album_artist,
          year: t.year,
          genre: t.genre,
          track_number: t.track_number,
          disc_number: t.disc_number,
          duration: t.duration,
          bitrate: t.bitrate,
          bits_per_sample: t.bits_per_sample,
          sample_rate: t.sample_rate,
          channels: t.channels,
          audio_format: t.audio_format,
          mime_type: t.mime_type,
          file_size: t.file_size,
          extra_tags: null,
          thumbnail_path: t.thumbnail_path,
          last_scanned_at: NOW,
          liked: t.favorite,
        }));
      case "get_tracks_liked":
        return TRACKS.filter((t) => t.favorite).map((t) => ({ path: t.path }));
      case "get_queue":
        return queueState;
      case "replace_queue_tracks":
        if (Array.isArray(args.payload)) queueState = { ...queueState, tracks: args.payload as typeof queueState.tracks };
        return null;
      case "update_queue_state_index":
        if (typeof args.currentIndex === "number") queueState = { ...queueState, currentIndex: args.currentIndex };
        return null;
      case "open_file":
        if (typeof args.path === "string") mockTrackPath = args.path;
        return makeAudioFile(typeof args.path === "string" ? args.path : undefined);
      case "play_file":
        if (typeof args.path === "string") mockTrackPath = args.path;
        mockPosition = 0;
        mockPlaying = true;
        mockPlayAnchorMs = Date.now();
        emitMockEvent("playback-pipeline", makePipeline(typeof args.path === "string" ? args.path : undefined));
        setTimeout(() => emitMockEvent("playback-preparing", false), 20);
        return null;
      case "pause_play":
        if (mockPlaying) {
          mockPosition += ((Date.now() - mockPlayAnchorMs) / 1000) * mockSpeed;
          mockPlaying = false;
        } else {
          mockPlayAnchorMs = Date.now();
          mockPlaying = true;
        }
        return null;
      case "stop_play":
        mockPlaying = false;
        mockPosition = 0;
        return null;
      case "seek_to":
        if (typeof args.position === "number" && Number.isFinite(args.position)) {
          mockPosition = Math.max(0, args.position);
          mockPlayAnchorMs = Date.now();
        }
        return null;
      case "get_player_position": {
        const raw = mockPlaying
          ? mockPosition + ((Date.now() - mockPlayAnchorMs) / 1000) * mockSpeed
          : mockPosition;
        return Number.isFinite(raw) && raw >= 0 ? raw : 0;
      }
      case "get_progress": {
        const active = TRACKS.find((item) => item.path === mockTrackPath) ?? TRACKS[0];
        const total = Number.isFinite(active.duration) && active.duration >= 0 ? active.duration : 0;
        const raw = mockPlaying
          ? mockPosition + ((Date.now() - mockPlayAnchorMs) / 1000) * mockSpeed
          : mockPosition;
        const current = Number.isFinite(raw) && raw >= 0 ? (total > 0 ? Math.min(raw, total) : raw) : 0;
        return [current, total];
      }
      case "playback_speed":
        return mockSpeed;
      case "set_playback_speed":
        if (typeof args.speed === "number") mockSpeed = args.speed;
        return null;
      case "get_volume":
        return mockVolume;
      case "set_volume":
        if (typeof args.volume === "number") mockVolume = args.volume;
        return null;
      case "get_output_devices":
        return [
          {
            name: "Chord Mojo 2",
            displayName: "Chord Mojo 2 (USB DAC)",
            manufacturer: "Chord Electronics",
            driver: "WASAPI",
            isDefault: false,
            sampleRates: [44100, 48000, 88200, 96000, 176400, 192000, 384000, 768000],
            sampleFormats: ["24-bit int", "32-bit int"],
            maxChannels: 2,
            minBufferFrames: 64,
            maxBufferFrames: 4096,
            isHires: true,
            wasapiId: "mock-mojo-2",
            bus: "USB",
            isSelected: true,
          },
          {
            name: "Speakers (Realtek High Definition Audio)",
            displayName: "Speakers (Realtek High Definition Audio)",
            manufacturer: "Realtek",
            driver: "WASAPI",
            isDefault: true,
            sampleRates: [44100, 48000, 96000],
            sampleFormats: ["16-bit int", "24-bit int"],
            maxChannels: 2,
            minBufferFrames: 128,
            maxBufferFrames: 4096,
            isHires: false,
            wasapiId: "mock-realtek",
            bus: "HDAUDIO",
            isSelected: false,
          },
        ];
      case "get_lyrics":
      case "refresh_lyrics": {
        const active = TRACKS.find((item) => item.path === args.path) ?? TRACKS[0];
        if (active.id === "trk-9") {
          return {
            track_id: active.id,
            plain:
              "Warm amber glowing on the studio glass\nHold every breath as the cymbals pass\nReels spin slow through the velvet night\nTracing every note in champagne light\nStatic fades softly when the chords collide\nStay right here on the analog side",
            synced:
              `[00:00.00]<00:00.00>Warm <00:00.70>amber <00:01.60>glowing <00:02.60>on <00:03.00>the <00:03.40>studio <00:04.40>glass<00:05.60>\n` +
              `[00:06.50]<00:06.50>Hold <00:07.20>every <00:08.00>breath <00:09.00>as <00:09.40>the <00:09.85>cymbals <00:10.90>pass<00:12.10>\n` +
              `[00:13.00]<00:13.00>Reels <00:13.80>spin <00:14.55>slow <00:15.40>through <00:16.10>the <00:16.55>velvet <00:17.50>night<00:18.80>\n` +
              `[00:19.80]<00:19.80>Tracing <00:20.75>every <00:21.55>note <00:22.35>in <00:22.75>champagne <00:24.00>light<00:25.20>\n` +
              `[00:26.20]<00:26.20>Static <00:27.15>fades <00:28.00>softly <00:29.00>when <00:29.60>the <00:30.05>chords <00:31.00>collide<00:32.30>\n` +
              `[00:33.20]<00:33.20>Stay <00:34.00>right <00:34.80>here <00:35.60>on <00:36.05>the <00:36.50>analog <00:37.60>side<00:39.00>`,
            source: "sidecar",
            fetched_at: Date.now(),
            lrclib_id: null,
          };
        }
        if (active.id === "trk-10") {
          return {
            track_id: active.id,
            plain: `हो, मन्नै सांभ-सांभ राखे तेरे झांझराँ के जोड़े\nसारी रात जागे नैना तेरी याद में\nदिल की गली में तेरे नाम की महक\nहर सांस बोले बस तेरी ही कहानी\nरंग में रंगीली दुनिया लागे सूनी-सूनी\nतू जो मुसकाए तो खिल जाए सवेरा`,
            synced:
              `[00:00.00] हो, मन्नै सांभ-सांभ राखे तेरे झांझराँ के जोड़े\n[00:09.00] सारी रात जागे नैना तेरी याद में\n[00:18.00] दिल की गली में तेरे नाम की महक\n[00:27.00] हर सांस बोले बस तेरी ही कहानी\n[00:36.00] रंग में रंगीली दुनिया लागे सूनी-सूनी\n[00:45.00] तू जो मुसकाए तो खिल जाए सवेरा`,
            source: "lrclib",
            fetched_at: Date.now(),
            lrclib_id: 99001,
          };
        }
        return {
          track_id: active.id,
          plain: `Sodium lamps along the wet avenue\nBrass and felt inside a quiet room\nEvery breath hangs in champagne light\nHold the final chord until midnight fades\nAnalog tape spinning slow and true\nGlass reflections drifting into blue`,
          synced:
            `[00:00.00]Sodium lamps along the wet avenue\n[00:14.00]Brass and felt inside a quiet room\n[00:32.00]Every breath hangs in champagne light\n[00:48.00]Hold the final chord until midnight fades\n[01:05.00]Analog tape spinning slow and true\n[01:22.00]Glass reflections drifting into blue`,
          source: "sidecar",
          fetched_at: Date.now(),
          lrclib_id: null,
        };
      }
      case "dlna_status":
        return { running: false, friendly_name: "Sonora", port: 8200, url: null };
      case "dlna_get_settings":
        return { enabled: false, friendly_name: "Sonora", port: 8200, uuid: "mock-uuid" };
      case "resolve_cover_thumbnail":
        return typeof args.path === "string" ? args.path : "";
      case "resolve_blurred_cover":
        return null;
      case "get_library_dirs":
        return [
          {
            id: "dir-1",
            library_id: 1,
            path: "/music",
            name: "music",
            is_recursive: true,
            is_active: true,
            watch_enabled: false,
            include_patterns: null,
            exclude_patterns: null,
            total_files: TRACKS.length,
            total_size: 980000000,
            last_scan_at: NOW,
            scan_status: "completed",
            scan_error: null,
            created_at: NOW,
            updated_at: NOW,
          },
        ];
      case "get_servers":
      case "servers_check":
      case "get_launch_commands":
      case "take_launch_commands":
      case "get_unavailable_dirs":
      case "get_podcasts":
      case "get_radios":
      case "get_recent_radios":
        return [];
      default:
        if (/^(get|list|search)_.*s$/.test(cmd)) return [];
        return null;
    }
  }

  (window as unknown as Record<string, unknown>).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (event: string, eventId: number) => {
      eventListeners.get(event)?.delete(eventId);
    },
  };

  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {
    metadata: {
      currentWindow: { label: "main" },
      currentWebview: { windowLabel: "main", label: "main" },
    },
    callbacks,
    invoke: mockInvoke,
    convertFileSrc: (filePath: string) => filePath,
    transformCallback: (callback?: (payload: unknown) => void, once = false) => {
      const id = nextCbId++;
      if (callback) callbacks.set(id, { fn: callback, once });
      return id;
    },
    unregisterCallback: (id: number) => {
      callbacks.delete(id);
    },
  };

  console.info("[Sonora devBrowserMock] Active at localhost — mocking Tauri IPC for browser preview.");
}
