-- Genres de chaque piste, un par ligne : « Jazz; Funk » peut compter pour Jazz et pour Funk.
-- Tenue à jour par des déclencheurs ; l'application les recrée avec les séparateurs choisis
-- (`genre_delimiters`). Elle ne fait que refléter `library_cache.genre`.
CREATE TABLE library_track_genres (
    track_id TEXT NOT NULL,
    library_id INTEGER NOT NULL,
    name TEXT NOT NULL,
    k TEXT NOT NULL,
    PRIMARY KEY (track_id, k)
) WITHOUT ROWID;

CREATE INDEX idx_ltg_library_k ON library_track_genres(library_id, k);

-- Une bibliothèque déjà remplie garde ses genres entiers, comme avant, jusqu'à la question du
-- démarrage. Une installation neuve sépare d'office (point-virgule) et ne la voit jamais.
INSERT OR IGNORE INTO settings (key, value)
SELECT 'genre_delimiters', '' WHERE EXISTS (SELECT 1 FROM library_tracks);
INSERT OR IGNORE INTO settings (key, value)
SELECT 'genre_split_asked', '1' WHERE NOT EXISTS (SELECT 1 FROM library_tracks);

-- Déclencheurs sans séparateur (un tag = un genre), les mêmes que ceux que l'application pose
-- pour un réglage vide (test `migration_triggers_match_the_generated_ones`).
CREATE TRIGGER trg_ltg_track_insert AFTER INSERT ON library_tracks BEGIN
    DELETE FROM library_track_genres WHERE track_id = NEW.id;
    INSERT OR IGNORE INTO library_track_genres (track_id, library_id, name, k)
    SELECT track_id, library_id, name, k FROM (
        SELECT lt.id AS track_id, lt.library_id AS library_id, gs.value AS name, LOWER(gs.value) AS k, MIN(gs.key) AS position
        FROM library_tracks lt
        JOIN library_cache lc ON lc.id = lt.cache_id
        JOIN json_each(json_array(lc.genre)) gs
        WHERE lt.id = NEW.id AND lc.genre IS NOT NULL AND lc.genre != '' AND gs.value IS NOT NULL
        GROUP BY lt.id, LOWER(gs.value)
    );
END;

CREATE TRIGGER trg_ltg_track_update AFTER UPDATE OF id, library_id, cache_id ON library_tracks
WHEN OLD.id IS NOT NEW.id OR OLD.library_id IS NOT NEW.library_id OR OLD.cache_id IS NOT NEW.cache_id BEGIN
    DELETE FROM library_track_genres WHERE track_id IN (OLD.id, NEW.id);
    INSERT OR IGNORE INTO library_track_genres (track_id, library_id, name, k)
    SELECT track_id, library_id, name, k FROM (
        SELECT lt.id AS track_id, lt.library_id AS library_id, gs.value AS name, LOWER(gs.value) AS k, MIN(gs.key) AS position
        FROM library_tracks lt
        JOIN library_cache lc ON lc.id = lt.cache_id
        JOIN json_each(json_array(lc.genre)) gs
        WHERE lt.id = NEW.id AND lc.genre IS NOT NULL AND lc.genre != '' AND gs.value IS NOT NULL
        GROUP BY lt.id, LOWER(gs.value)
    );
END;

CREATE TRIGGER trg_ltg_track_delete AFTER DELETE ON library_tracks BEGIN
    DELETE FROM library_track_genres WHERE track_id = OLD.id;
END;

CREATE TRIGGER trg_ltg_cache_insert AFTER INSERT ON library_cache BEGIN
    DELETE FROM library_track_genres WHERE track_id IN (SELECT id FROM library_tracks WHERE cache_id = NEW.id);
    INSERT OR IGNORE INTO library_track_genres (track_id, library_id, name, k)
    SELECT track_id, library_id, name, k FROM (
        SELECT lt.id AS track_id, lt.library_id AS library_id, gs.value AS name, LOWER(gs.value) AS k, MIN(gs.key) AS position
        FROM library_tracks lt
        JOIN library_cache lc ON lc.id = lt.cache_id
        JOIN json_each(json_array(lc.genre)) gs
        WHERE lt.cache_id = NEW.id AND lc.genre IS NOT NULL AND lc.genre != '' AND gs.value IS NOT NULL
        GROUP BY lt.id, LOWER(gs.value)
    );
END;

CREATE TRIGGER trg_ltg_cache_update AFTER UPDATE OF id, genre ON library_cache
WHEN OLD.id IS NOT NEW.id OR OLD.genre IS NOT NEW.genre BEGIN
    DELETE FROM library_track_genres WHERE track_id IN (SELECT id FROM library_tracks WHERE cache_id = OLD.id) OR track_id IN (SELECT id FROM library_tracks WHERE cache_id = NEW.id);
    INSERT OR IGNORE INTO library_track_genres (track_id, library_id, name, k)
    SELECT track_id, library_id, name, k FROM (
        SELECT lt.id AS track_id, lt.library_id AS library_id, gs.value AS name, LOWER(gs.value) AS k, MIN(gs.key) AS position
        FROM library_tracks lt
        JOIN library_cache lc ON lc.id = lt.cache_id
        JOIN json_each(json_array(lc.genre)) gs
        WHERE lt.cache_id = NEW.id AND lc.genre IS NOT NULL AND lc.genre != '' AND gs.value IS NOT NULL
        GROUP BY lt.id, LOWER(gs.value)
    );
END;

CREATE TRIGGER trg_ltg_cache_delete AFTER DELETE ON library_cache BEGIN
    DELETE FROM library_track_genres WHERE track_id IN (SELECT id FROM library_tracks WHERE cache_id = OLD.id);
END;

INSERT OR IGNORE INTO library_track_genres (track_id, library_id, name, k)
    SELECT track_id, library_id, name, k FROM (
        SELECT lt.id AS track_id, lt.library_id AS library_id, gs.value AS name, LOWER(gs.value) AS k, MIN(gs.key) AS position
        FROM library_tracks lt
        JOIN library_cache lc ON lc.id = lt.cache_id
        JOIN json_each(json_array(lc.genre)) gs
        WHERE 1 = 1 AND lc.genre IS NOT NULL AND lc.genre != '' AND gs.value IS NOT NULL
        GROUP BY lt.id, LOWER(gs.value)
    );
