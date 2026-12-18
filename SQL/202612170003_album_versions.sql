-- Album présent en plusieurs qualités : celle choisie pour lui, et le fichier choisi pour un titre.
ALTER TABLE library_albums ADD COLUMN version_sound TEXT;
ALTER TABLE library_tracks ADD COLUMN version_pick INTEGER NOT NULL DEFAULT 0;
