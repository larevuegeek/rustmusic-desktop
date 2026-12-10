-- Mot à mot de LRCLIB pour des paroles lues dans les fichiers (#70) ; NULL : pas encore cherché.
ALTER TABLE lyrics ADD COLUMN online_words TEXT;
ALTER TABLE lyrics ADD COLUMN online_words_checked_at INTEGER;
