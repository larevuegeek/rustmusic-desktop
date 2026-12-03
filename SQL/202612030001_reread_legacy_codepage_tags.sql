-- Tags écrits en code page Windows (1250 Europe centrale, 1251 cyrillique, 1252) mais annoncés
-- en ISO-8859-1 : « Fina³ » au lieu de « Finał ». Ils sont désormais relus dans le bon code page ;
-- les fichiers concernés (ID3, WAV, AIFF, DSD) seront relus au prochain rescan (date effacée = « changé »).
UPDATE library_files
SET modified_at = NULL
WHERE path NOT LIKE 'remote://%'
  AND lower(extension) IN ('mp3', 'wav', 'aif', 'aiff', 'aifc', 'dsf', 'dff')
  AND path IN (
    SELECT path FROM library_cache
    WHERE title GLOB '*[' || char(128) || '-' || char(255) || ']*'
       OR artist GLOB '*[' || char(128) || '-' || char(255) || ']*'
       OR album GLOB '*[' || char(128) || '-' || char(255) || ']*'
       OR album_artist GLOB '*[' || char(128) || '-' || char(255) || ']*'
       OR genre GLOB '*[' || char(128) || '-' || char(255) || ']*'
  );
