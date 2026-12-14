-- La date d'ajout d'une fiche distante valait l'heure de la synchro : la date du
-- serveur (`DateCreated`) n'était pas lue, et « Ajouté récemment » classait les
-- albums dans l'ordre d'écriture. Une lecture complète remet chaque date d'après
-- le serveur ; on en lance une une fois pour les bibliothèques de serveur.
UPDATE library SET remote_full_listed_at = NULL WHERE server_id IS NOT NULL;
