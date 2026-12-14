-- Dates d'ajout des serveurs (#103) : chaque bibliothèque distante relue en entier une fois.
UPDATE library SET remote_full_listed_at = NULL WHERE server_id IS NOT NULL;
