-- « Cet album semble en contenir deux » : bandeau ignoré pour cet album (#108).
ALTER TABLE library_albums ADD COLUMN split_hint_off INTEGER NOT NULL DEFAULT 0;
