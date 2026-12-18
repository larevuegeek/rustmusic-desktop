-- Listes .m3u, .m3u8 et .xspf vues pendant l'analyse : proposées une seule fois.
-- status : new, later, refused, imported, album (elle ne liste que l'album de son dossier).
CREATE TABLE found_playlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id INTEGER NOT NULL REFERENCES library(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'new',
    UNIQUE(library_id, path)
);
