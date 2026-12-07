-- Paroles mot à mot : le document Lyricsfile (YAML) de LRCLIB ou du fichier posé à côté.
-- NULL : pas encore demandé (cache d'avant cette version) ; vide : rien de mot à mot.
ALTER TABLE lyrics ADD COLUMN lyricsfile TEXT;
