-- Radio écoutée à la fermeture : elle revient dans le lecteur au lancement suivant (#110).
ALTER TABLE queue_state ADD COLUMN radio_url TEXT;
