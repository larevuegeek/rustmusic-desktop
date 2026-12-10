-- En-têtes privés d'un serveur (proxy inverse, Cloudflare Access, Basic) : JSON [{"name","value"}].
ALTER TABLE media_servers ADD COLUMN custom_headers TEXT NULL;
