-- Boucle A-B réglée à la main (#129), en secondes depuis le début du titre ; NULL : début ou fin.
CREATE TABLE track_loops (
    path TEXT PRIMARY KEY NOT NULL,
    start_at REAL NULL,
    end_at REAL NULL
);
