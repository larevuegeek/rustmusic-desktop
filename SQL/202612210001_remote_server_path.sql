-- Chemin du fichier sur le serveur (relatif à sa bibliothèque) : vue Dossiers d'une bibliothèque distante.
-- NULL : jamais lu ; vide : le serveur n'en donne pas.
ALTER TABLE library_files ADD COLUMN server_path TEXT NULL;
-- Bibliothèques distantes relues en entier une fois, pour le remplir.
UPDATE library SET remote_full_listed_at = NULL WHERE server_id IS NOT NULL;
