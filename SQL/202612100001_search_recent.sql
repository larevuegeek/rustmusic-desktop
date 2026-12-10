-- Recherches récentes : éléments ouverts depuis la recherche, par profil et par source
-- (-1 : toutes). Un élément n'y figure qu'une fois ; le plus récent a le plus grand id.

CREATE TABLE search_recent (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  profil_id INTEGER NOT NULL,
  source_id INTEGER NOT NULL DEFAULT -1,
  kind TEXT NOT NULL,
  item TEXT NOT NULL,
  cover TEXT NULL,
  picked_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY (profil_id) REFERENCES profil(id) ON DELETE CASCADE,
  UNIQUE (profil_id, source_id, kind, item)
);

CREATE INDEX idx_search_recent_profil ON search_recent(profil_id, source_id, id);
