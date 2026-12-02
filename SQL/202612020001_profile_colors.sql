-- Couleurs de profil plus foncées : l'initiale blanche reste lisible sur chacune.
UPDATE profil SET color = '#0284c7' WHERE lower(color) = '#0ea5e9';
UPDATE profil SET color = '#d97706' WHERE lower(color) = '#f59e0b';
UPDATE profil SET color = '#e11d48' WHERE lower(color) = '#f43f5e';
UPDATE profil SET color = '#65a30d' WHERE lower(color) = '#84cc16';
UPDATE profil SET color = '#ea580c' WHERE lower(color) = '#f97316';
UPDATE profil SET color = '#db2777' WHERE lower(color) = '#ec4899';
UPDATE profil SET color = '#0d9488' WHERE lower(color) = '#14b8a6';
