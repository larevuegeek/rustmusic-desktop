-- Début des dernières lectures réussies du catalogue d'un serveur, par bibliothèque (UTC) :
-- toutes lectures confondues, et lectures complètes (les seules qui voient les suppressions).
ALTER TABLE library ADD COLUMN remote_listed_at TEXT NULL;
ALTER TABLE library ADD COLUMN remote_full_listed_at TEXT NULL;
