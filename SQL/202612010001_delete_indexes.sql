-- Retirer un serveur ou une grande bibliothèque prenait de longues secondes (26 s pour vider
-- le cache de tags de 10 000 titres, plus de 4 s pour la bibliothèque) : chaque ligne
-- supprimée faisait parcourir en entier les tables qui la référencent sans index.

-- Clés étrangères sans index.
CREATE INDEX IF NOT EXISTS idx_lf_cache_id ON library_files(cache_id);
CREATE INDEX IF NOT EXISTS idx_pi_track_id ON playlist_items(library_track_id);
CREATE INDEX IF NOT EXISTS idx_library_server_id ON library(server_id);
CREATE INDEX IF NOT EXISTS idx_tl_cache_id ON track_liked(library_cache_id);
CREATE INDEX IF NOT EXISTS idx_playlists_library_id ON playlists(library_id);
CREATE INDEX IF NOT EXISTS idx_lp_album_id ON library_pins(library_album_id);
CREATE INDEX IF NOT EXISTS idx_bj_library_id ON batch_journal(library_id);

-- Titres d'un album dans une bibliothèque (déclencheur de `library_album_artists`) : sans
-- statistiques, SQLite prenait l'index de `library_id` seul et relisait toute la bibliothèque.
CREATE INDEX IF NOT EXISTS idx_lt_library_album ON library_tracks(library_id, library_album_id);

-- Doublons exacts d'autres index : chacun alourdit les ajouts et les suppressions.
DROP INDEX IF EXISTS idx_library_tracks_library;
DROP INDEX IF EXISTS idx_library_tracks_artist;
DROP INDEX IF EXISTS idx_library_tracks_album;
DROP INDEX IF EXISTS idx_lta_library;
DROP INDEX IF EXISTS idx_lta_artist;
DROP INDEX IF EXISTS idx_lta_track_id;
