# Changelog

## [0.6.0] - Non publiée

### Depuis la bêta 1
- Tout ce qu'apporte la 0.5.14 : boucle A-B (#129), réouverture sur le dernier profil utilisé
  (#130), blocs de l'accueil déplaçables pendant la lecture (#126), mini-lecteur sous Wayland
  (#127, #128), file de lecture gardée pour chaque profil, fermeture soudaine sous Windows.
- Fichiers WavPack et TTA abîmés (karbon-audio #1) : un en-tête faux ne réclame plus des
  gigaoctets de mémoire et n'occupe plus le décodeur pendant une minute.
- **Linux : « Dummy Output » et sorties muettes** (#123) : la carte son est rouverte à la fin
  d'une lecture exclusive même quand sa sortie d'origine a été rechoisie entre-temps dans les
  réglages Son. Quitter pendant une lecture exclusive arrête la lecture avant de rendre la carte.
  Une carte restée sans sortie est réparée au lancement et après chaque lecture exclusive. Merci à
  @AJPoulter.
- **Linux, AppImage : « Afficher dans le dossier » n'ouvrait rien** (#134) : les programmes ouverts par
  RustMusic (gestionnaire de fichiers, navigateur, outils PipeWire) recevaient les bibliothèques de
  l'AppImage et plantaient sur un système plus récent, comme Ubuntu 26.04. Ils démarrent maintenant
  avec l'environnement du système. Merci à @CosmewGH.
- **Linux, sortie exclusive : « Dummy Output » pendant la lecture** (#123) : choisir dans les réglages
  Son du système la sortie que RustMusic occupait en exclusif la laissait muette. RustMusic la rend
  maintenant au système et continue au même endroit en mode partagé, avec un avis. La choisir de
  nouveau dans RustMusic rétablit le mode exclusif. Merci à @AJPoulter.
- **Podcasts : impossible de se désabonner** (#135) : le menu se fermait avant de demander la
  confirmation, et rien n'était supprimé. « Se désabonner » ouvre maintenant une fenêtre de
  confirmation, depuis une carte comme depuis la page du podcast. Même correction pour supprimer une
  playlist de serveur depuis son menu. Merci à @aef100.
- **Playlists intelligentes : comparer l'année** (#136) : « supérieur à », « au moins », « inférieur à »,
  « au plus » et « entre » s'ajoutent aux opérateurs du champ Année. « Année entre 1945 et 1969 » tient
  en une seule condition. Merci à @Santyjazz.
- **Lancer un mix** depuis un morceau, un album ou un artiste (#138) : dans leur menu « … », et par un
  bouton sur la page de l'artiste. RustMusic tire 50 titres proches de votre bibliothèque, d'après les
  genres, l'époque et l'artiste. Un genre rare compte plus qu'un genre très répandu. Merci à
  @Santyjazz.
- **Lecture sans fin** (#139) : au dernier titre de la file, RustMusic ajoute 20 titres proches de
  votre bibliothèque, et ainsi de suite. Ils s'affichent dans la file, qui reste modifiable. Un titre
  déjà dans la file ne revient pas tant qu'il en reste d'autres. À activer par le bouton ∞ du panneau
  File, ou dans Paramètres › Général › Lecture. Merci à @Santyjazz.
- **Ajouter le titre en cours à une playlist** : le bouton du lecteur devient un petit « + », après
  l'année et le genre. Son menu montre les pochettes des playlists. À partir de huit, les dernières
  utilisées passent en tête et un champ de recherche apparaît : quelques lettres, puis Entrée.
- **Playlists intelligentes : la fenêtre restait sur son sablier** (#137) quand la bibliothèque
  contenait plusieurs centaines de tags différents ; impossible d'en créer ou d'en modifier une. Les
  tags les plus répandus sont maintenant proposés, ainsi que ceux de la playlist. Merci à @Santyjazz.
- **Démarrage lent des grandes bibliothèques** (#137) : l'accueil relisait les tags de tous les
  morceaux, soit presque toute la base. Il ne lit plus que l'essentiel, et ses blocs se chargent en
  même temps. Au premier lancement, la base se prépare une fois, en quelques secondes. Merci à
  @Santyjazz.
- **Pochettes illisibles** (#137) : une image précédée de sa description dans le fichier est
  retrouvée. Des données qui ne sont pas une image sont ignorées, et la pochette du dossier est prise
  à la place. Merci à @Santyjazz.
- **Statistiques** : le classement des morceaux les plus écoutés restait toujours vide.
- **Notes des fichiers FLAC et Ogg importés avec la 0.5** : une note `RATING` de 1 à 5, comme
  l'écrivent dBpoweramp et Mp3tag, y était lue sur 100. « 5 » donnait une demi-étoile et le reste
  zéro. Elles sont corrigées une fois, en arrière-plan, sans nouvelle analyse ; celles données dans
  RustMusic ne changent pas.
- **Note changée dans le fichier** par un autre logiciel : l'analyse la reprend, sauf si le morceau a
  été noté dans RustMusic.
- **Morceaux de plusieurs heures** (#132) : quand un fichier n'annonce pas sa durée ou en annonce
  une fausse (MP3 ou Ogg mis bout à bout, MP3 sans index, FLAC et WAV enregistrés en direct), elle
  est retrouvée en quelques lectures. Le temps s'affiche, le morceau n'est plus coupé et la barre
  de lecture mène au bon endroit au lieu de repartir du début. Une durée fausse déjà dans la
  bibliothèque se corrige à la lecture du titre. Merci à @Sekharaiwb.
- **Petits écrans** (1366 × 768, 1024 × 600) : la fenêtre s'ouvre à une taille qui tient à l'écran,
  sans passer sous la barre des tâches, s'agrandit normalement sous Linux Mint Xfce et se réduit
  jusqu'à 1024 × 560, au lieu de 1100 × 760.
- **File de lecture à réordonner** : un titre à venir se glisse à sa place par la poignée, dans le
  panneau File comme dans le mini-lecteur. La liste défile près des bords et Échap annule. Un clic
  droit propose « Lire ensuite », « Monter », « Descendre » et « Retirer de la file ».
- **Décaler les paroles** : de 2 secondes plus tôt à 2 secondes plus tard, dans le menu des paroles,
  pour une enceinte ou un casque qui joue en retard. Le réglage est gardé pour chaque sortie audio
  et suivi par le mot à mot et le mini-lecteur.
- **Molette sur le volume** : 5 % par cran, 1 % avec Maj, dans la barre de lecture, le lecteur en
  grand et le mini-lecteur.
- **Dossiers** : « Lire ensuite » et « Ajouter tout à la file » dans la vue Dossiers, et un menu au clic
  droit sur chaque dossier, sous-dossiers compris. Le titre en cours continue.
- **Mode économe** (Paramètres › Apparence) : un interrupteur coupe les fonds flous, les animations
  et les décors, pour un ordinateur ancien ou une batterie. Les autres réglages sont gardés. Il
  remplace « Effets visuels ».
- **Lecteurs réseau (UPnP/DLNA) : conversion en WAV** quand l'appareil ne lit pas un format, par
  exemple l'ALAC sur certains amplis. Un format qu'il n'annonce pas part en WAV au lieu d'être
  refusé. Un morceau accepté, puis refusé ou arrêté aussitôt, est rejoué une fois en WAV, et ce
  format part ensuite en WAV vers cet appareil jusqu'à la fermeture. Fréquence et profondeur du
  fichier sont gardées, sauf au-delà de 4 Go ou des limites de l'appareil. Le son part sans attente
  et le saut fonctionne. La chaîne audio montre la conversion. Ce que l'appareil lit déjà part
  exactement comme avant, et le DSD n'est jamais converti.
- **AirPlay 2, à l'essai** (Paramètres › Réseau, sous « AirPlay », éteint par défaut) : la musique
  part vers un appareil AirPlay 2. S'il affiche un code, il se saisit une seule fois. Essayé avec
  une Apple TV seulement : d'autres appareils peuvent refuser, et les Sonos Era et Samsung ne sont
  pas encore pris en charge. Réglage éteint, AirPlay marche comme avant.
- **Paroles : balise `[offset:]` des fichiers `.lrc`** : elle décalait les lignes dans le mauvais
  sens.
- **File de lecture remplacée par l'ancienne** : de la musique lancée pendant l'ouverture de
  RustMusic ou à la fin d'une analyse pouvait voir sa file revenir à la précédente.
- **Onglets de la bibliothèque** : sur une fenêtre étroite, ils se resserrent au lieu de laisser une
  grosse barre de défilement.

### Nouveautés
- **Nouveau moteur audio** : lecture, décodage, tags et sortie son passent par karbon-audio, le
  moteur écrit pour RustMusic en Rust et déjà utilisé par RustMusic Server. Il remplace
  symphonia, libopus, cpal et les sorties propres à chaque système. Réglages, bibliothèque et
  sortie choisie sont gardés.
- **Nouveaux formats : APE, WavPack, TTA, Musepack, WMA, DTS et AC-3 (E-AC-3 compris)**.
  Importés, ouverts, déposés sur la fenêtre et classés par qualité ; WMA Lossless et DTS-HD
  Master Audio comptent comme sans perte. Tags et pochettes modifiables. Vers un lecteur réseau
  ou par le serveur DLNA, ces fichiers partent en WAV stéréo. Relancer l'analyse d'une
  bibliothèque ajoute ceux qu'elle ignorait. Le DSD compressé (DST) des fichiers DFF est lu aussi.
- **AAC+ (HE-AAC) lu en entier**, aigus compris, dans les radios, les podcasts et les fichiers.
  L'avertissement « étouffé » disparaît, et une station qui propose plusieurs flux est lue au
  meilleur débit.
- **DSD natif sans le mode exclusif** : « DSD natif (DoP) » s'active seul, sans passer par la
  sortie exclusive. Changer de morceau ou se déplacer garde le DAC en DSD, sans clic.
- **DSD multicanal sur un DAC stéréo** : au choix, « DSD stéréo » (comme avant) ou « PCM », dans
  Paramètres › Audio.
- **AirPlay** : les fichiers DSD sont convertis au lieu d'être refusés, le nom, le logo et les
  titres d'une radio s'affichent sur l'appareil, et un échec de connexion dit pourquoi.
- **Vitesse des podcasts** aussi en sortie exclusive.
- **Changement de sortie pendant la lecture** : appliqué tout de suite, à la seconde entendue,
  sans attendre le morceau suivant.

### Corrections
- Un titre avec perte au-dessus de 48 kHz n'est plus affiché « Hi-Res » sur sa ligne.
- Pochette de dossier `cover.avif` reconnue.
- Tags d'un MP3 modifiés : un bloc APE qui ne change pas est recopié à l'identique.
- Valeurs liées décalées quand une règle utilisait deux fois le même tag.

### Technique
- karbon-audio 0.3.9. Une soixantaine de dépendances en moins ; compiler RustMusic ne demande
  plus CMake ni libasound2-dev. Paquets Linux : ALSA et PulseAudio sont chargés au lancement.

## [0.5.14] - 2026-12-26

### Nouveautés
- **Boucle A-B** (#129) : avec « répéter le titre », un titre joue son intro, puis tourne sans fin
  entre deux points, sans coupure. Pensé pour la musique de jeu. Le bouton « A-B », au bout de la
  barre de lecture, pose les points à l'oreille, les ajuste à 10 ms près et fait écouter le raccord.
  Ils sont gardés dans la bibliothèque, le fichier n'est pas modifié. Sans réglage, les tags
  `LOOPSTART` avec `LOOPLENGTH` ou `LOOPEND` sont suivis. Un titre qui tourne compte pour une seule
  écoute. Le bouton se retire dans Paramètres › Apparence. Merci à @CosmewGH.
- **Dernier profil utilisé** (#130) : l'application se rouvre sur lui, et non plus toujours sur le
  premier. Merci à @AJPoulter.

### Corrections
- **Glisser un bloc de l'accueil** (#126) : en mode Personnaliser, le geste n'est plus coupé
  pendant la lecture, et le bloc se prend n'importe où, plus seulement par son étiquette. La page
  défile tant que la souris reste près du bord. Les onglets, les tuiles, les sections et les
  playlists de la barre latérale en profitent aussi. Merci à @Nabukodonosor.
- **Linux, Wayland : épingle du mini-lecteur et du micro-lecteur** (#127) : Wayland ne laisse pas
  une application se mettre au premier plan, et l'épingle s'allumait sans effet. Elle ouvre
  maintenant le menu de fenêtre du bureau, où GNOME et KDE proposent de garder la fenêtre au
  premier plan. Merci à @CosmewGH.
- **Linux, Wayland : mini-lecteur depuis une fenêtre agrandie** (#128), en plein écran ou collée à
  un bord : il prend sa taille normale au lieu de rester trop grand. Merci à @CosmewGH.
- **File de lecture des autres profils** : seule celle du premier profil était gardée. Chaque
  profil retrouve maintenant la sienne.
- **Windows : fermeture soudaine de l'application** (karbon-ui #3), quand un texte souligné et
  raccourci par « … » mêlait deux sens d'écriture. Merci à @backtracker.
- karbon-ui 0.3.57.

## [0.5.13] - 2026-12-25

### Corrections
- **Partage réseau remonté sous un autre nom** : la mise à jour de la bibliothèque n'échoue plus
  quand des fichiers avaient déjà été ouverts à leur nouvel emplacement. L'historique d'écoute
  et les titres aimés suivent.
- **Progression d'un scan** suivie en direct dans la barre d'état, sur toute la bibliothèque et
  avec le fichier en cours, au lieu de repartir de zéro à chaque dossier.

## [0.5.12] - 2026-12-23

### Corrections
- **Linux : sortie exclusive sur une carte qui porte plusieurs sorties** (#123) : sur un
  portable, jouer en exclusif sur le HDMI laisse au système les haut-parleurs et le casque de la
  même carte, au lieu de tout couper (GNOME n'affichait plus que « Dummy Output »). Une carte à
  sortie unique, comme un DAC USB, est mise hors service comme avant. Une carte dont la sortie a
  été changée dans les réglages Son pendant la lecture est relancée à la fin. « Dummy Output »
  n'apparaît plus dans la liste des sorties, et un choix déjà fait sur elle revient à la sortie
  du système. Merci à @AJPoulter.
- **« Pochette » dans le menu Tags de l'Atelier** (#124) : le bouton ne faisait rien. Il ouvre
  maintenant le choix d'une image, posée sur les titres sélectionnés et écrite avec « Écrire »,
  les autres images des fichiers gardées ; « Annuler » la retire. Merci à @yrael-codes.
- **macOS : la fenêtre rouvre sur l'écran où elle a été fermée** (#125), à la même position,
  au lieu de revenir sur un autre écran quand plusieurs sont branchés. Merci à @ascorti.
- karbon-ui 0.3.55.

## [0.5.11] - 2026-12-21

### Nouveautés
- **RustMusic en russe** : « Русский » dans Paramètres › Général, choisi d'office sur un
  système en russe. Nombres accordés selon les trois formes du russe (1 трек, 3 трека,
  5 треков, 21 трек), mois au bon cas dans les dates. Merci à @lsnsk pour la demande.
- **Vue Dossiers des bibliothèques distantes** : avec un serveur RustMusic, Subsonic,
  Navidrome, Jellyfin, Emby ou DLNA, la vue Dossiers montre l'arborescence du serveur au lieu
  d'une page vide. Les bibliothèques déjà synchronisées sont relues une fois en entier pour
  l'obtenir. Merci à willremi.

### Corrections
- **Coupures en DSD natif** (macOS surtout) : quand le disque ou iCloud tarde à livrer le
  fichier, la réserve de lecture tient maintenant 20 s au lieu de 4 s environ, et le DAC reste
  ouvert pendant qu'un morceau suivant met du temps à s'ouvrir, au lieu d'être fermé en route.
  Un silence dû au disque est écrit dans le journal.
- **Menu de l'icône de barre système sous GNOME** (#113) : plus de curseur d'attente pendant
  une quinzaine de secondes après un choix dans le menu, et le titre affiché suit le morceau
  suivant quand il démarre seul. Merci à @AJPoulter.
- **« À suivre » sur l'accueil** (#119) : plus de titres déjà écoutés après une reprise de la
  lecture. La file vient d'abord, puis des titres écoutés récemment et un choix au hasard,
  chacun sous son intitulé ; « Voir la file » n'accompagne que la file. Merci à @AJPoulter.
- **Ajouter une sélection à une playlist** : la liste des playlists de la barre de sélection
  s'affiche de nouveau, et propose les playlists de la source des morceaux (locale ou serveur).
  Un message prévient quand aucun titre n'a pu être ajouté, ou seulement une partie.
  Merci à willremi.
- karbon-ui 0.3.54.

## [0.5.10] - 2026-12-18

### Nouveautés
- **Séparer un album fusionné** (#108) : deux albums du même titre rangés dans le même dossier
  ne restent plus réunis de force. « Séparer cet album… » dans le menu « ⋯ » propose un
  découpage (par artiste et par année) ou laisse répartir les titres à la main ; un bandeau le
  signale sur la page album quand le découpage est sûr. « Annuler » et « Réunir les albums »
  reviennent en arrière, les fichiers ne sont jamais modifiés et la séparation est gardée aux
  analyses suivantes. Merci à @pdg-31415.
- **Afficher ou masquer la fenêtre d'un raccourci** (#109) : un raccourci global au choix, ou
  la commande `/showhide` ; `/hide` démarre RustMusic dans la barre système. Merci à @FabiRich.
- **La radio retrouvée au lancement** (#110) : la station écoutée à la fermeture revient dans
  le lecteur, prête à relancer, et repart seule avec « Lancer la lecture au démarrage » ou
  `/play`, même si le réseau arrive après. « Reprendre là où je m'étais arrêté » vaut pour les
  morceaux, les épisodes et les radios. Merci à @FabiRich.
- **Titres précédents dans la file** (#111) : une section repliée au-dessus du titre en cours,
  dans la file et le mini-lecteur ; un clic sur un titre y revient et la file continue à
  partir de lui. Merci à @FabiRich.
- **Libérer la carte son en pause, aussi en exclusif et en DSD natif** (#107) : après 15 s de
  pause, le DAC est rendu au système sous Windows, Linux et macOS ; la reprise relance le
  morceau au même endroit. Merci à @backtracker pour l'idée.
- **Tags des MP3 lus champ par champ** (#112) : ID3v2 d'abord, puis le bloc APE, puis
  l'ID3v1. Les MP3 déjà importés et incomplets sont relus une fois au lancement, note et
  J'aime gardés. Merci à @pdg-31415.
- **Déposer des fichiers sur la fenêtre** (#116, Windows) : fichiers, dossiers et playlists
  glissés depuis l'explorateur montrent leur pochette, leur titre et leur qualité ; à gauche
  « Lire maintenant », à droite « Ajouter à la file », ou « Importer et lire » et « Importer
  seulement » pour des playlists. Rien n'entre dans la bibliothèque sans un clic sur
  « Ajouter à… ». Merci à @flowirin.
- **Playlists trouvées et playlists VLC** (#116) : les playlists rencontrées pendant l'analyse
  d'un dossier sont annoncées une fois, puis proposées dans une fenêtre avec la part de titres
  retrouvés (« Playlists trouvées » dans le menu Gérer). Les `.xspf` de VLC s'importent comme
  les `.m3u`, dans l'ordre, même si le dossier a changé de disque. Une playlist sans aucun
  titre de la bibliothèque n'est plus créée vide.
- **Qualité : un album à chaque niveau où il a des titres** : « Hi-Res » revient dès qu'un
  titre 24 bits existe, même si l'album contient aussi du MP3 ou du 16 bits ; la page du
  niveau, la lecture et le mix ne prennent que ces titres.
- **Un album en plusieurs qualités sur une seule fiche** : chaque titre listé une fois, la
  qualité se choisit sur la page album, titre par titre au survol, ou pour le titre en cours
  dans la barre d'état, sans perdre la position. Note et J'aime communs, titres présents dans
  une seule qualité gardés et signalés. Réglages « Réunir les qualités d'un même album » et
  « Qualité préférée » dans Paramètres › Audio ; petits badges sous le nom dans les listes
  d'albums ; Hi-Res en doré, DSD en violet.
- **Filtres sur les fiches** : bouton Filtres sur les pages d'un genre, d'une période, d'un
  compositeur, d'un mix, d'un niveau de qualité et des playlists, avec le panneau des listes
  sans l'axe de la page. Les années se choisissent une à une en plus des décennies, et « Sans
  genre » devient une case sous les genres.
- **Une barre d'outils commune** aux listes et aux fiches, toujours rangée de la même façon ;
  densité en trois niveaux (Compacte, Standard, Aérée) pour les lignes et les cartes ;
  « Tout sélectionner » dans la barre du bas ; tris départagés pour un ordre stable.
- **Atelier d'un seul tenant** : un volet réunit « Ma sélection » et les catégories à corriger,
  sans perdre les modifications en cours ; il se replie (Ctrl B) en colonne d'icônes en
  glissant. Recherche d'un album, d'un artiste ou d'un morceau (Ctrl F) quand la sélection est
  vide, et « Ajouter à l'Atelier » dans les menus.
- **Ordre des onglets de la bibliothèque** modifiable sans les tuiles : dans Paramètres ›
  Apparence, ou au clic droit sur un onglet. Les onglets de la page Artistes prennent le style
  de ceux de la bibliothèque.
- **Barre latérale vide masquée** : repliée et sans rien à montrer, elle disparaît et le
  contenu prend toute la largeur ; le bouton du haut la rouvre.

### Corrections
- **Longues playlists** : l'application ne se ferme plus à l'ouverture d'une playlist, d'un
  album ou d'un artiste de plus de 600 titres environ. Une page trop lourde ramène à la page
  précédente avec un message, au lieu de fermer RustMusic.
- **Clic après défilement** dans les morceaux d'un genre, d'une période ou d'un compositeur :
  le bon titre est lancé.
- **Sortie audio** : message de nouveau affiché quand une sortie disparaît, échec signalé
  quand le DAC exclusif est déjà pris à la reprise. DSD natif : un DAC lent à s'ouvrir n'est
  plus abandonné, une lecture relancée juste après un arrêt n'est plus coupée.
- **Tags MP3** (#112) : titre, artiste et album lus de nouveau quand mp3gain a ajouté son bloc
  APE, champs de l'ID3v1 gardés à l'enregistrement, champ vidé retiré de tous les blocs, année
  lue dans une date complète.
- **Menu de l'icône de barre système grisé sous GNOME** (#113) : Pause, Suivant et Quitter
  répondent de nouveau. Merci à @AJPoulter.
- **Pas de relance après une mise à jour sous Linux** (#114) : la relance, la réinitialisation
  et le lancement au démarrage visent le nouveau programme, et l'AppImage elle-même. Effet à
  partir de la mise à jour suivante. Merci à @AJPoulter.
- **Vue Dossiers en grille** (#115) : les morceaux d'un dossier sans sous-dossier s'affichent
  de nouveau. Merci à @flowirin.
- **Import d'une playlist** : deux morceaux de même dossier et de même nom (« CD1/01.flac »)
  ne se confondent plus, adresses `file://`, relatives et partages réseau compris.
- karbon-ui 0.3.51.

## [0.5.9] - 2026-12-15

### Nouveautés
- **Albums en un seul fichier avec une feuille CUE** (#105) : un album gravé dans un seul FLAC,
  Opus, WAV, MP3 ou DSD s'affiche et s'écoute morceau par morceau. La feuille peut être un
  fichier `.cue` à côté de l'audio ou intégrée à ses tags. Chaque morceau a son titre, son
  artiste et sa durée, se met en playlist et s'enchaîne sans blanc avec le suivant ; le DSD
  natif et le bit-perfect restent intacts. Les lecteurs du réseau reçoivent chaque morceau en
  WAV, ou en DSF pour un album DSD. Une playlist exportée en `.m3u8` indique l'album et le
  début de chaque morceau, lisibles par VLC. RustMusic ne découpe et ne modifie jamais le
  fichier d'origine : ses tags et son nom ne se changent pas depuis l'app. Les albums déjà
  importés de plus de dix minutes sont découpés au premier lancement, leur note et leur J'aime
  repris sur chaque morceau. Merci à @pdg-31415 pour l'idée.
- **Une croix pour vider les champs de recherche** (#106) : la recherche du haut l'affiche dès
  qu'elle contient du texte, et le curseur y reste pour une nouvelle recherche. Les champs qui
  n'en avaient pas la reçoivent aussi : genres du panneau Filtres, pochette, portrait, colonnes
  et recherches de tags en ligne. Merci à @pdg-31415.
- **« Tout voir » sur la discographie d'un artiste** (#104) : le carrousel se déplie en grille,
  et ce choix est retenu pour les artistes suivants. Le carrousel reste l'affichage par défaut.
- **De l'artiste au compositeur** (#104) : la page d'un artiste qui est aussi compositeur
  affiche un lien vers sa page compositeur, avec le nombre d'albums. Merci à
  @miguelmonfortenicolas.

### Corrections
- **Tri des albums absent des pages compositeur** (#104) : le tri (Année, Titre, Artiste) était
  retenu d'un compositeur à l'autre, mais ses boutons n'étaient pas affichés. Ils le sont.
- **DSD natif coupé à chaque morceau sous macOS** : sans sortie choisie dans RustMusic, le
  morceau suivant d'un album DSD repassait en PCM. L'accès exclusif retire le DAC de la sortie
  par défaut de macOS, et RustMusic suivait la nouvelle, souvent les haut-parleurs du Mac. Le
  morceau suivant reste désormais sur le DAC en cours, sans coupure.

## [0.5.8] - 2026-12-14

### Nouveautés
- **Tri des albums retenu sur les pages artiste et compositeur** (#104) : le tri choisi sur
  une page d'artiste (Année, Album, Titre, et son sens) devient celui des pages d'artiste
  suivantes, et le tri de l'onglet Albums d'un compositeur (Année, Titre, Artiste) celui des
  autres compositeurs, même après un redémarrage. Les deux sont retenus à part : l'année pour
  la pop, le titre pour le classique. Les albums sans date restent en fin de liste dans les
  deux sens. Merci à @miguelmonfortenicolas.

### Corrections
- **« Ajoutés récemment » avec un serveur Jellyfin, Emby ou Subsonic** (#103) : les albums
  d'une bibliothèque de serveur étaient datés de leur dernière synchronisation, si bien que
  l'accueil montrait toujours les derniers écrits, pas ceux vraiment ajoutés sur le serveur.
  La date d'ajout du serveur est désormais lue pour chaque morceau, et un album prend celle de
  son morceau le plus récent. Les bibliothèques déjà synchronisées sont corrigées à la
  synchronisation suivante, sans réécrire les morceaux ni retélécharger les pochettes ; DLNA et
  RustMusic Server, qui ne donnent pas de date, ne changent pas. Merci à @backtracker.
- **Fenêtre réduite dans la barre système sous Wayland** (#101, Linux) : la fenêtre masquée
  restait déclarée au compositeur, et GNOME montrait une application « Unknown » dans le dock ;
  relancer RustMusic ouvrait un second processus avec une seconde icône. Masquer retire
  désormais vraiment la fenêtre, et une relance ramène la fenêtre déjà ouverte (une instance par
  dossier de données, sous Windows, Linux et macOS). Les commandes comme `/next` passent à
  l'instance ouverte sans montrer la fenêtre. Sans zone de notification (GNOME sans
  l'extension AppIndicator), fermer la fenêtre quitte l'application. Merci à @AJPoulter.

## [0.5.7] - 2026-12-13

### Nouveautés
- **Options d'affichage des listes de titres** : sur les pages album et artiste, un bouton
  « ⋯ » remplace « Jaquettes » et ouvre un menu avec la densité de la liste (Compacte,
  Standard ou Aérée), chacune illustrée d'une miniature, et l'interrupteur des jaquettes. La
  densité change la hauteur des lignes et, sur la page artiste, l'écart entre les albums ;
  elle est retenue et vaut pour toutes les listes de titres groupées par album (pages album,
  artiste, morceau, genre et playlist).
- **Pages de détail sur toute la largeur** (#25) : les pages album, artiste, morceau, genre,
  playlist et podcast ne s'arrêtent plus à 1 400 px sur les grands écrans ; les boutons et les
  flèches d'en-tête se calent au bord droit. En très grand écran, les listes de titres passent
  à trois colonnes et la page morceau range Audio, Tags et Album, Artiste, Fichier côte à côte ;
  les grands titres gardent une largeur lisible. Merci à @miguelmonfortenicolas.

### Corrections
- **Année lue comme 2802** (#99) : une date complète taguée par Picard en ID3v2.3
  (« 1983-02-28 ») donnait l'année 2802, le jour-mois du cadre TDAT étant pris pour une
  année. Seule l'année (TYER) compte désormais, et une année plus loin que l'an prochain est
  écartée. Un simple « Rescanner » corrige les morceaux et albums déjà importés. Merci à
  @DejayRezme.
- **Plantage du pilote graphique en cours d'écoute** (#98, Linux) : sous Linux et macOS,
  un plantage du pilote graphique n'était retenu que dans les 30 premières secondes. Il
  l'est désormais à tout moment de la session : au lancement suivant, le mode de rendu
  automatique dessine avec le processeur, un avis le dit, et choisir « GPU » dans Réglages →
  Apparence → Options expert permet de réessayer la carte graphique. Merci à @AJPoulter.

## [0.5.6] - 2026-12-11

Une version façonnée par vos retours : la barre de recherche du haut se centre, l'accueil
part d'une disposition « En bandes » plus nette, le bouton J'aime rejoint les commandes du
lecteur avec la couleur du morceau, et les pages de la bibliothèque s'alignent sur la même
grille. Le panneau des paroles range ses actions dans un menu « ⋯ », le bouton de la barre
latérale peut se masquer partout, et les Réglages se replient d'un clic. Côté corrections,
des fichiers de l'ordinateur ne peuvent plus atterrir dans une bibliothèque de serveur
(#97), et l'en-tête de la file compte ce qui reste à écouter (#96).

### Nouveautés
- **Réglages : tout replier d'un clic** : à droite de « Rétablir », un bouton replie toutes les
  sections de la page, puis les déplie de nouveau. Il apparaît dès qu'une page a au moins
  deux sections repliables.
- **Barre de recherche du haut** (#88) : centrée par défaut, les flèches à gauche et les
  boutons à droite gardant chacun leur place ; en fenêtre étroite, c'est elle qui rétrécit
  d'abord. Réglages → Apparence → Boutons affichés, « Barre de recherche » : Centrée ou
  À gauche, comme avant. Merci à @Neo-Hamilton.
- **Accueil par défaut** (#87) : nouvelle disposition « En bandes », un bloc par ligne, tous
  sur toute la largeur ; c'est désormais celle de départ et celle du bouton « Par défaut ».
  « Équilibrée » reste au choix dans Personnaliser, et une disposition déjà enregistrée ne
  change pas. Merci à @Neo-Hamilton.
- **Bouton J'aime du lecteur** (#90) : il rejoint les commandes centrales, à gauche
  d'Aléatoire, ce qui équilibre les deux côtés du bouton Lecture. Un titre aimé prend la
  couleur du morceau, comme dans les listes, au lieu du rose fixe ; le mini-lecteur aussi.
  Merci à @Neo-Hamilton.
- **Pages de la bibliothèque** (#86) : Genres, Années et Qualité prennent la grille
  d'Albums, avec autant de colonnes à largeur égale ; la recherche de Genres a la même
  largeur que celle des autres pages. Le « Filtrer N… » du champ compte ce qui reste une
  fois les filtres appliqués. Albums et Artistes proposent « Mix aléatoire » en en-tête ;
  « Ajouter un dossier » reste dans Gérer → Dossiers. Merci à @Neo-Hamilton.
- **Bouton de la barre latérale** (#89) : « Replier / déplier la barre latérale » se masque
  aussi quand la barre est repliée. Masqué en haut, il passe dans la barre latérale : entrée
  « Replier la barre latérale » du menu « ⋯ » (à côté de Fichier / Dossier, ou du choix de
  bibliothèque) une fois dépliée, bouton en tête de la colonne une fois repliée. Sans menu
  « ⋯ » disponible, il revient dans la barre du haut. Merci à @Neo-Hamilton.
- **Panneau des paroles** (#91) : les badges disent ce qui est synchronisé, « Ligne par
  ligne » ou « Mot à mot ». Le choix Mot à mot / Ligne par ligne et les actions
  (Enregistrer, Télécharger en texte, Imprimer, Rechercher à nouveau) passent dans un menu
  « ⋯ », ce qui laisse la place au titre et à la source. Sans paroles, le grand bouton
  « Rechercher à nouveau » reste au centre. Merci à @Neo-Hamilton.
- **Lecteur en grand** (#93, #94) : le lecteur à gauche et le panneau de la file et des
  paroles partagent un seul fond, d'un seul tenant : l'interface floutée par défaut, ou la
  pochette floutée. Les deux volets glissent l'un vers l'autre sans jointure ; l'ombre
  n'apparaît que sur le panneau seul, lecteur masqué. Une animation en fondu est aussi
  proposée. Le fond et l'animation se règlent depuis le panneau (icône à côté de « Masquer
  le lecteur ») ou dans Paramètres → Apparence → Lecteur. Le halo de la pochette ne se
  rétrécit plus à la fin de l'ouverture. Sur une fenêtre étroite, la taille du fichier
  s'efface de la ligne audio pour que le badge de sortie reste à côté du format.
  Merci à @Neo-Hamilton.

### Corrections
- **Import local et serveurs** (#97) : un dossier ou des fichiers de l'ordinateur ajoutés
  alors qu'une bibliothèque de serveur (Emby, Jellyfin, Subsonic…) était ouverte partaient
  dans cette bibliothèque : « Cet ordinateur » restait à 0 titre et le rescan ne relisait
  jamais ces fichiers. Ils vont désormais toujours dans une bibliothèque de l'ordinateur
  (l'ouverte, sinon celle par défaut, sinon la première, sinon une nouvelle). Choisir une
  source sans bibliothèque ferme celle qui était ouverte, sans laisser ses dossiers à
  l'écran, et le sélecteur de l'en-tête ne montre que les bibliothèques de la source
  choisie. La page d'import n'annonce « Première bibliothèque » que s'il n'en existe aucune
  sur l'ordinateur. Les titres déjà rangés dans un serveur n'y sont pas déplacés : il suffit
  de réimporter le dossier. Merci à @backtracker pour l'enquête.
- **En-tête de la file** (#96) : le nombre de morceaux et la durée comptent ce qui reste à
  écouter, morceau en cours compris, et baissent au fil de la lecture. La durée déduit la
  partie déjà écoutée du morceau en cours. Merci à @Neo-Hamilton.
- **Recherche et apostrophes** (#95) : « D'Angelo » tapé au clavier trouve aussi
  « D’Angelo » écrit avec l'apostrophe typographique, et inversement : recherche globale,
  pages Artistes et Albums, onglet Morceaux et compositeurs. Les noms restent tels que les
  tags les donnent. Merci à @Neo-Hamilton.
- **Accès aux réglages** (#92) : « Profil et menu » ne se masque plus dans la barre du haut,
  son menu menant aux réglages ; il était possible de ne plus trouver les réglages une fois
  la barre latérale repliée. Nouveau raccourci Ctrl+, (⌘+, sous macOS) pour les ouvrir,
  modifiable dans Réglages → Raccourcis, où les touches de ponctuation s'affichent telles
  qu'elles sont gravées (« , », « = », « - »). Merci à @Neo-Hamilton.
- **Page Mix** : le bouton « Créer un mix » de l'en-tête ouvrait l'ajout d'un dossier ; il
  ouvre maintenant la création d'un mix, comme la carte de la page.

## [0.5.5] - 2026-12-10

La file et les paroles se réunissent dans un seul panneau, avec le lecteur en grand à
gauche (#71, #81). Les paroles d'un fichier reçoivent le mot à mot de LRCLIB (#70),
s'impriment et se téléchargent. Un serveur derrière un proxy (Cloudflare Access, Basic,
en-têtes privés) se connecte (#79), la recherche garde ses ouvertures récentes, la
couleur d'accent est libre (#73), et les pages Albums, Morceaux, Artistes et Genres ont
un panneau Filtres. Les grandes bibliothèques défilent sans blocage ni trou (#74),
l'enchaînement sans blanc des morceaux d'un serveur est fiabilisé (#78), et une option
rend la carte son pendant une longue pause (#77).

### Nouveautés
- **File et paroles réunies** (#71) : un seul panneau à droite, avec deux onglets File et
  Paroles en tête. Un clic passe de l'un à l'autre sans fermer le panneau, et les boutons
  File et Paroles du lecteur ouvrent directement le bon onglet. Les deux onglets ont la
  même largeur et le même fond, la pochette floutée aux couleurs de l'album. Chacun a sa
  ligne d'outils : la file affiche le nombre de morceaux et leur durée totale, avec le
  bouton Vider ; les paroles affichent le titre et l'artiste, avec leurs outils habituels.
  Le bouton lecture/pause en double de la file disparaît. Merci à @Neo-Hamilton pour
  l'idée et les maquettes.
- **Panneau « En cours »** (#81) : quand la file ou les paroles sont ouvertes, le lecteur
  s'affiche en grand à gauche, sur le fond assombri : pochette (un clic l'agrandit),
  titre, artistes, album et année cliquables, commandes de lecture, barre de
  progression, volume et qualité du fichier (format, bits et fréquence, débit, état de
  la chaîne audio comme « Bit-perfect »). Le fond se floute d'abord, puis les deux
  panneaux glissent ensemble, l'un depuis la gauche, l'autre depuis la droite ; à la
  fermeture, l'inverse. Le bouton « Masquer le lecteur à gauche » des outils de la file
  et des paroles revient au fond flouté seul, avec la carte du morceau en cours dans la
  file ; le choix est retenu et se règle aussi dans Réglages → Apparence. Sous 1024 px
  de large, le lecteur à gauche reste masqué. Merci à @Neo-Hamilton pour l'idée et les
  maquettes.
- **Serveur derrière un proxy** (#79) : le formulaire d'ajout d'un serveur (Subsonic,
  Jellyfin, Emby, RustMusic Server) a une section « Accès derrière un proxy » pour des
  en-têtes privés : jeton de service Cloudflare Access, authentification Basic (Subsonic
  et Emby), ou tout en-tête demandé par un proxy inverse. Ils accompagnent chaque
  requête vers ce serveur (bibliothèque, pochettes, paroles, lecture, hors-ligne), et
  seulement vers lui : une redirection vers une autre adresse est refusée, et hors
  réseau local l'adresse doit être en HTTPS. Les valeurs, masquées à la saisie, ne sont
  jamais réaffichées ni écrites dans le journal ; la fiche du serveur montre seulement
  les noms des en-têtes. Merci à @wnka pour l'idée.
- **Couleur d'accent libre** (#73) : dans Réglages → Apparence, la pastille « + » ouvre
  un sélecteur de couleur sous les pastilles (carré de saturation et de clarté, barre de
  teinte, aperçu, valeur hexadécimale à taper). La couleur s'applique au relâchement ou
  à la validation du code ; la pastille prend ensuite cette couleur et garde son « + »
  pour la modifier. Merci à @Neo-Hamilton pour l'idée du sélecteur.
- **Mot à mot de LRCLIB pour vos paroles** (#70) : des paroles lues dans le fichier (tags
  ou `.lrc`) sans instants par mot s'affichent tout de suite, puis le mot à mot est
  cherché sur LRCLIB en arrière-plan, une seule fois par morceau. Seuls les mots de la
  même chanson sont gardés : au moins 60 % des lignes du fichier doivent se retrouver
  dans celles de LRCLIB. Le bouton Mots / Lignes apparaît alors ; le badge indique LRCLIB
  pour les mots et le `.lrc` pour les lignes. Le bouton Enregistrer écrit seulement le
  `.lyricsfile.yaml` à côté des paroles existantes, et l'enregistrement automatique le
  fait seul si le format choisi garde les mots. « Rechercher à nouveau » relit le fichier
  et interroge LRCLIB de nouveau.
- **Seulement les paroles synchronisées** : nouveau réglage dans Réglages → Général →
  Paroles. Un texte sans horodatage n'est alors ni affiché ni enregistré, et le volet des
  paroles explique pourquoi ; le mini-lecteur suit le même réglage.
- **Paroles à imprimer** : le volet des paroles a un bouton Imprimer. Une fenêtre règle
  la page avant l'impression : taille du texte (jusqu'à « Karaoké »), alignement à gauche
  ou centré, une ou deux colonnes, et ce qui figure en tête (titre, artiste, album et
  année, pochette, traductions s'il y en a), avec l'aperçu de la première page. La page
  s'ouvre dans le navigateur, prête à imprimer ; les couplets ne sont jamais coupés
  entre deux pages. La mise en page est gardée pour la fois suivante.
- **Paroles en texte** : un bouton Télécharger écrit les paroles dans un fichier .txt du
  dossier Téléchargements (« Artiste - Titre.txt »), sans jamais écraser un fichier.
  L'enregistrement à côté du morceau garde son bouton, désormais une disquette.
- **Images agrandies** : un clic sur la pochette d'un album ou sur le portrait d'un artiste,
  dans leur page, l'affiche en grand (le portrait reste rond) ; clic droit pour la copier.
  La pochette agrandie du lecteur est aussi plus nette.
- **Années de l'artiste** : dans la page d'un artiste, la première et la dernière année
  mènent chacune à la page de leur année ; le bouton « … » à côté propose les décennies
  de sa discographie.
- **Boutons de côté de la souris** : les boutons Précédent et Suivant d'une souris (et
  les touches du même nom de certains claviers) reviennent à la page précédente ou
  passent à la suivante, comme dans un navigateur.
- **Afficher dans l'Explorateur** (le Finder sur Mac) : le clic droit sur un album ou
  un artiste, et le menu « … » d'un artiste, ouvrent son dossier ; pour un morceau,
  l'entrée existante prend ce nom. Les cartes et lignes d'artistes ont maintenant un
  menu au clic droit.
- **Accueil** : dans le morceau en cours, l'artiste, l'album et l'année mènent à leur page.
- **Artistes du lecteur cliquables** : quand un morceau a plusieurs artistes, chacun mène à
  sa propre page, comme les genres juste en dessous. Une option dans Réglages → Apparence →
  Lecteur n'affiche que l'artiste de l'album.
- **Pastille de sortie masquable** : dans Réglages → Apparence → Boutons affichés, « Nom de
  la sortie audio » masque la pastille du périphérique en bas à droite du lecteur ; le
  bouton de sortie à côté du volume reste.
- **Sous-titres de l'accueil masquables** : en mode Personnaliser, un bouton dans la pastille
  de chaque section qui en a un (Pour vous, Vos mix, Au fil des décennies, Vos playlists)
  masque ou rétablit son sous-titre ; Annuler et Rétablir le suivent.
- **Page Genres : recherche en liste et panneau Filtres** : en tapant, une liste propose
  les genres avec leurs pochettes et leur poids, et l'on en coche plusieurs ; la grille ne
  montre plus qu'eux. Le bouton Filtres ouvre un panneau : un curseur « Masquer les petits
  genres » (de 5 à 1 000 titres au moins, avec les genres gardés et masqués en direct),
  les décennies, les niveaux de qualité en tuiles à sigle coloré et les formats, à choix
  multiples et tirés de la bibliothèque. Chaque filtre actif reste en pastille à côté de la
  recherche. Remplace
  « Principaux » et « Sans genre ».
  Décennies, niveaux et formats jouent ensemble sur un même album (« Hi-Res des années
  2010 ») ; les cartes ne comptent plus que ces albums et leurs titres, avec leurs
  pochettes, et le total s'affiche sous la recherche. Ouvrir un genre garde ces filtres,
  en pastilles retirables sur sa fiche ; la lecture depuis une carte les suit aussi.
- **Pages Albums, Morceaux et Artistes : panneau Filtres** : le même panneau que la page
  Genres remplace les boutons (Compilations, Lossless, Favoris, Sans pochette, Sans portrait)
  et les menus Genre, Année et Qualité. En tête, des bascules propres à chaque page (Albums :
  « Sans pochette » et « Sans genre » ; Morceaux : « Favoris » et « Sans pochette » ;
  Artistes : « Sans portrait ») ; puis un champ « Choisir parmi N genres » qui déroule la
  liste à cocher et sa recherche, les décennies, le type (album, single, EP, compilation ;
  pas pour les artistes), les niveaux de qualité et les formats, à choix multiples. Chaque
  rubrique se recompte sur ce qui passe les autres (en albums, en titres ou en artistes),
  et chaque filtre actif reste en pastille retirable à côté de la recherche. Un artiste
  porte les genres, décennies, niveaux et formats de tous les albums où il figure. La
  recherche raccourcit pour que les filtres tiennent sur la même ligne. Sur la page
  Artistes, « Tous les artistes », « Artistes d'album » et « Compositeurs » deviennent des
  onglets en grand titre, avec leur nombre en exposant.
- **Compléter un morceau sans tags depuis le lecteur** : quand le morceau en cours n'a pas
  de titre, d'artiste ou d'album, un petit crayon paraît à côté de son titre. Il ouvre
  « Compléter ce morceau » : le chemin du fichier en couleurs (artiste, année, album,
  numéro, titre), les champs déjà remplis d'après le nom du fichier, le dossier et le
  dossier parent (« Artiste - Année - Album », « 02 - Titre », dossiers « CD 2 », faces de
  vinyle, mots de format comme « FLAC » écartés, compilations « VA » ou « BO » sans artiste
  inventé), chacun avec sa source. Un interrupteur complète aussi les autres morceaux du
  dossier, à cocher un par un : artiste, album et année partagés, titre et numéro propres
  à chaque fichier ; les tags déjà remplis restent. L'onglet « Chercher en ligne » prépare
  la recherche depuis le dossier (MusicBrainz ou Deezer) ; l'album choisi est rapproché
  des fichiers par numéro et par nom, et reprend la pochette. « Ouvrir dans l'atelier »
  y verse ces fichiers.
- **Atelier des tags : propositions tirées du chemin** : en éditant une case vide, une
  liste propose des valeurs tirées du nom du fichier, du dossier et du dossier parent,
  groupées par source. ↑ ↓ pour choisir, Entrée pour valider, Tab pour valider et passer
  à la même case de la ligne suivante ; « Remplir toute la colonne de la même façon »
  applique la même règle à toutes les cases vides de la colonne. Rien n'est écrit avant
  « Écrire ».
- **Recherches récentes** : un clic dans la recherche vide (ou Ctrl K) montre les derniers
  morceaux, albums et artistes ouverts depuis la recherche, avec leur pochette ou leur
  photo. Sous chaque nom, l'artiste, l'album et l'année mènent à leur page. Une croix
  retire un élément (Suppr au clavier), « Tout effacer » vide la liste. Seul ce qui a
  vraiment été ouvert est noté, par profil et par source. Réglages → Général →
  Recherche : en liste ou en vignettes, 3, 5 ou 10 éléments, ou pas d'historique du tout.

### Corrections
- Fermeture brutale au clic sur « … » d'un album dont le tag Album est vide (#84) : le menu
  s'ouvre, nommé « Album inconnu », comme la carte. Même garde pour les menus des
  playlists, radios, podcasts, filtres et éléments épinglés. Un tag Album vide ou fait
  d'espaces compte désormais comme absent au scan. Merci à @DejayRezme.
- Atelier des tags : « Écrire » restait éteint tant qu'on n'avait pas appuyé sur Entrée, et
  la saisie se perdait au clic sur une autre case (#83). La valeur tapée compte maintenant
  tout de suite et est validée avant tout autre geste (autre case, autre ligne, tri,
  « Écrire »), dans le tableau comme dans le panneau. Merci à @miguelmonfortenicolas.
- Lecteur : le bouton Lecture est exactement centré au-dessus de la barre de progression,
  quels que soient la largeur et les boutons affichés de chaque côté ; son ombre est plus
  douce.
- Grandes bibliothèques en grille large (#74) : la grille des albums, artistes ou genres
  ne reste plus bloquée près du début sur un grand écran. Les longues listes (albums,
  artistes, genres, page d'un genre, dossiers, épisodes d'un podcast, atelier des tags,
  file d'attente) passent par la grille fenêtrée de karbon-ui : elle demande elle-même
  les cartes autour de la vue, en rangées entières, et la barre de défilement couvre
  toute la liste dès l'ouverture. Merci à @aitonydev pour le diagnostic.
- Défilement rapide des grilles : plus de trous ni de clignotement, les rangées du bas
  sont bâties d'un coup au lieu de 12 cartes par image. Les pochettes visibles passent
  avant celles déjà dépassées, et se décodent en parallèle sous Windows : en plein
  écran, 7 à 13 fois moins de pochettes d'attente qu'avant. Les miniatures des
  pochettes ajoutées depuis la 0.5 sont de nouveau créées : sans elles, ces pochettes
  se décodaient en pleine taille à chaque affichage.
- Page d'un artiste : un clic sur un album de la discographie ouvre sa page (il dépliait
  seulement l'album dans la liste des titres, plus bas, hors de vue).
- L'année d'un album ou d'un morceau, dans leur page, mène à la page de cette année
  (elle ouvrait la liste des albums, ou une mauvaise décennie).
- Thème sombre avec contraste élevé : la couleur d'accent choisie s'applique ; elle
  était ignorée dans ce mode.
- Paroles : l'étiquette de la source nomme le fichier réellement lu (« fichier .lrc »,
  « fichier .lyricsfile.yaml »…) ; des paroles mot à mot ne sont plus annoncées comme
  venant d'un fichier .lrc (#69).
- Les messages d'erreur s'affichent dans la langue choisie partout (#63) : serveurs
  (Subsonic, Jellyfin, Emby, DLNA, RustMusic Server), podcasts, radios, lecteurs réseau
  et AirPlay, playlists intelligentes, écriture des tags, import d'un export, motifs de
  renommage. Le détail technique, en anglais, reste dessous.
- Un épisode de podcast ou un morceau de serveur qui ne peut pas se lire le dit dans une
  notification, et le lecteur s'arrête ; avant, rien ne s'affichait.
- Enchaînement sans blanc : le morceau suivant n'est plus compté comme écouté dès sa
  première seconde, et sa position de reprise n'est plus faussée par celle du précédent.
- L'application ne se ferme plus d'un coup au passage d'un morceau à l'autre en lecture
  sans blanc : la barre de progression recevait un instant la position du morceau
  précédent, plus grande que la durée du suivant. Pendant ce passage, le lecteur montre
  aussi le bon morceau au lieu du dernier de l'historique.
- Si l'interface s'arrête sur une erreur, RustMusic le dit dans une fenêtre et l'écrit
  dans le journal ; avant, l'application disparaissait sans aucun message.
- Pause prolongée (#77), option « Libérer la carte son en pause » (Réglages › Audio,
  désactivée par défaut) : après 15 s de pause, la sortie audio partagée est rendue au
  système. Le DAC peut se mettre en veille, la carte n'est plus bloquée pour les autres
  logiciels sous Linux en ALSA direct, et macOS retrouve son format habituel. La reprise
  rouvre la même sortie et repart exactement au même point ; une pause plus courte ne
  change rien. Merci à @wnka pour l'idée.
- Enchaînement sans blanc des morceaux d'un serveur (#78) : un morceau suivant dont le
  téléchargement a été coupé n'est plus enchaîné tronqué ; il est relancé normalement à
  son tour. Le morceau suivant annoncé n'est plus remplacé par une annonce plus ancienne
  quand la file change vite, et son téléchargement n'est plus abandonné au lancement d'un
  autre morceau. Merci à @wnka pour le diagnostic.

## [0.5.4] - 2026-12-08

Des raccourcis globaux pilotent la lecture depuis n'importe quelle application, Albums,
Morceaux et les fiches partagent des filtres Genre, Année et Qualité, la taille de
l'interface et chaque bouton des barres se règlent, et un onglet Atelier réunit
l'inventaire « À corriger » et l'éditeur de tags. Les raccourcis clavier refonctionnent,
les statistiques se mettent à jour en direct (#68), RustMusic se lance de nouveau sur
les Mac antérieurs à macOS 26, et la connexion à Emby et Jellyfin fonctionne avec un
nom d'ordinateur non latin.

### Nouveautés
- **Raccourcis globaux** (#65) : lecture/pause, morceau suivant ou précédent, avance et
  recul de 10 secondes, volume et sourdine, même quand une autre application est au
  premier plan (un jeu, un navigateur), ou depuis un bouton de souris lié à une
  combinaison. À activer dans Réglages → Raccourcis, puis « Choisir » et taper la
  combinaison pour chaque action. Une combinaison déjà prise par une autre application
  est signalée. Windows, macOS et Linux (X11 ; sous Wayland, le bureau demande
  confirmation et peut ouvrir ses propres réglages). Merci à @serenadezzz pour l'idée.
- **Sélection dans Années et Mix** : le bouton « Sélectionner » coche des décennies,
  des années (en grille ou dans les pastilles de la liste) ou des mix, puis les lit, les
  ajoute à la file, à une playlist ou les envoie aux tags et à l'atelier.
- **Mix en liste** : l'onglet Mix passe de la grille à la liste avec le bouton habituel ;
  chaque ligne montre la mosaïque, le genre, les artistes, le nombre de titres et la durée.
- **Fiche d'un mix** : un clic sur un mix ouvre sa fiche, comme pour un genre ou une
  année : le tirage du jour en morceaux, albums ou artistes, sa durée, ses années, ses
  artistes principaux, un nouveau tirage et le menu du mix. Le bouton rond lit le mix
  directement.
- **Fiche d'un niveau de qualité** : un clic sur une carte de l'onglet Qualité (Hi-Res,
  « 24/96 », « FLAC », « MP3 320 »…) ouvre sa fiche au lieu de l'onglet Albums filtré,
  avec la règle du niveau et ses titres en albums, morceaux ou artistes.
- **Filtres Genre, Année et Qualité** : Albums, Morceaux et les fiches (genre, décennie,
  année, qualité, mix, compositeur) ont les mêmes trois menus. Le menu Année range les
  années sous leur décennie, et chaque décennie se choisit d'un clic. Le menu Qualité
  remplace le bouton « Hi-Res » et propose les niveaux et leurs groupes (« 24/96 »,
  « FLAC »…). Chaque menu indique combien de choix restent avec les autres filtres, et
  une fiche ne montre pas le filtre de son propre axe.
- **Taille de l'interface** (Windows) : Réglages → Apparence agrandit ou réduit toute la
  fenêtre, de 75 % à 200 %. Ctrl + et Ctrl − passent d'une taille à l'autre, Ctrl 0
  revient à 100 % ; ces raccourcis se changent dans Réglages → Raccourcis. Le
  mini-lecteur garde sa taille.
- **Boutons affichés** : Réglages → Apparence → Boutons affichés règle bouton par bouton
  toute la barre du haut (recherche, minuteur, nouveautés, thème, profil en plus), la
  barre latérale dépliée (Fichier et Dossier, bibliothèque, dossiers, rescan, réglages)
  et la barre repliée (rescan et profil en plus). La ligne de la disposition actuelle
  est signalée. Les réglages restent toujours accessibles : le profil du haut et la roue
  de la barre latérale ne peuvent pas être masqués tous les deux. Les boutons minuteur,
  nouveautés et thème quittent Réglages → Général pour cette section.
- **Barre du haut dans les réglages** : les réglages gardent la barre du haut (flèches,
  recherche, profil et les autres boutons affichés) et les onglets du haut s'ils sont
  activés, pour en sortir d'un clic vers n'importe quelle page.
- **Onglet Atelier** : à ajouter dans Réglages → Apparence → Onglets affichés (ou en mode
  édition de la barre latérale). Il ouvre l'inventaire « À corriger », ou les morceaux
  en cours d'édition s'il y en a ; en sortir ramène à l'inventaire. L'inventaire est
  redessiné : part de la bibliothèque en ordre, une carte par gravité avec ce qu'elle
  veut dire, et une jauge par catégorie.

### Corrections
- Les raccourcis clavier de l'application (Espace, flèches, Ctrl+K, Ctrl+Maj+M…) et
  leur personnalisation fonctionnent de nouveau, sous Windows, macOS et Linux.
- Atelier de tags : l'application ne se ferme plus quand on y envoie toute la
  bibliothèque ; la table ne bâtit que les lignes proches de l'écran.
- macOS : l'application se lance de nouveau sur les versions antérieures à macOS 26
  (Sequoia, Sonoma…) ; elle s'arrêtait dès l'ouverture (#66).
- Emby et Jellyfin : la connexion n'échoue plus (« builder error ») quand le nom de
  l'ordinateur contient des caractères non latins (#64, merci à @backtracker pour
  l'analyse).
- Les erreurs des formulaires et des réglages (serveurs, scrobbling, DLNA, éditeur de
  tags, playlists…) s'affichent aussi traduites, plus seulement les notifications (#63).
- Sélection dans les listes de morceaux (onglet Morceaux, fiches artiste, album, genre,
  année…) : les cases à cocher s'affichent même quand la colonne « # » est masquée.
- Linux : les sorties audio d'une même carte ne portent plus le même nom tronqué
  (« Core Ultra 200V Series Processors HD Au… » trois fois). Le nom de la sortie
  (« Speaker + Headphones », « HDMI / DisplayPort 1 Output »…) passe en premier, la
  carte en dessous.
- Statistiques : les écoutes comptées apparaissent tout de suite, sur la page et à
  l'accueil ; avant, les chiffres ne bougeaient qu'au redémarrage (#68). Un morceau
  repris au lancement au-delà du seuil n'est plus compté une deuxième fois.
- Atelier de tags : une catégorie de « À corriger » ou une grosse sélection s'ouvre tout
  de suite ; les pochettes arrivent ensuite, les premières lignes d'abord. Avant,
  l'atelier attendait la dernière vignette (une vingtaine de secondes pour mille
  morceaux).

## [0.5.3] - 2026-12-07

Un onglet Qualité range les albums du DSD au MP3, l'accueil se compose en grille, les
paroles suivent la voix mot à mot et s'enregistrent à côté des morceaux, et les tuiles
de la bibliothèque se réorganisent à la main. Avec une série de corrections remontées
par les testeurs.

### Nouveautés
- **Onglet Qualité** : les albums rangés par niveau (DSD, Hi-Res, qualité CD, haute
  qualité à partir de 224 kbit/s, standard), puis par groupe : DSD64, DSD128, 24/96,
  24/192, FLAC, ALAC, MP3 320… En grille ou en liste ; un clic ouvre les albums
  filtrés, « Mix aléatoire » lance un mix du niveau ou du groupe. Un album est rangé
  selon son morceau le plus faible. L'onglet s'active dans Réglages → Apparence ou
  avec « Modifier les tuiles ».
- **Modifier les tuiles** : depuis le menu « … » de la barre latérale, les tuiles de
  la bibliothèque s'agitent comme sur un téléphone ; on les glisse pour changer leur
  ordre, « − » en masque une, « + » la remet. Les onglets suivent le même ordre.
- **Accueil en grille** : en mode Personnaliser, chaque bloc prend une taille (S, M,
  L ou XL), se glisse à sa place et s'étire en hauteur ; des dispositions toutes
  faites, et annuler / rétablir.
- **Paroles mot à mot** : quand LRCLIB les propose, les paroles s'allument mot par
  mot. Les paroles trouvées en ligne s'enregistrent à côté du morceau, en `.lrc`, en
  Lyricsfile ou les deux, à la demande ou d'office (Réglages → Général → Paroles)
  (#60).
- **Boutons affichés** (Réglages → Apparence) : les boutons de l'accueil, de la barre
  du haut, de la barre latérale repliée et du lecteur, montrés tels qu'ils
  apparaissent ; un clic les masque ou les remet. Le lecteur gagne un bouton
  « Ajouter à une playlist » (#61, merci à @Neo-Hamilton).
- **Artistes** : l'onglet propose Tous les artistes, Artistes d'album et Compositeurs,
  et retient le choix (#61).
- **Contrôles multimédia du système** : l'album est transmis, un champ vide efface
  celui du morceau précédent, l'icône de RustMusic remplace une pochette absente et
  la position suit les déplacements dans le morceau, sous Linux aussi. Music Presence
  reçoit ainsi des informations complètes (#59, merci à @MeterCraft).
- Les genres du lecteur se cliquent après l'année, les cartes de playlists et
  d'ajouts récents montrent ▶ au survol, et les avatars sont ronds dans les écrans
  de profil (#61).

### Corrections
- Lecture sans blanc : le lecteur ne passe plus à « Inactif » en enchaînant le
  morceau suivant (#62, merci à @Neo-Hamilton).
- La croix de la ligne d'état retire vraiment le morceau du lecteur.
- Dossiers synchronisés : un dossier ajouté à une bibliothèque qui en a déjà un
  apparaît tout de suite, et la fenêtre se met à jour pendant et après l'import.
- RustMusic Server : la connexion n'échoue plus quand le nom de l'ordinateur contient
  un accent ou un caractère non latin.
- Les messages d'erreur s'affichent traduits, au lieu de codes ou de textes bruts
  (#63, merci à @backtracker).
- Salutation de l'après-midi, mois des mix et textes du minuteur de veille traduits ;
  une section masquée ne réapparaît plus après une visite ; le point vert du scan
  s'éteint à la fin (#61).

## [0.5.2] - 2026-12-06

Les tags qui réunissent plusieurs genres (« Jazz; Funk », « Rap/Hip Hop ») comptent
désormais pour chacun d'eux, et l'ajout d'un morceau à une playlist depuis son menu
fonctionne de nouveau.

### Nouveautés
- **Genres multiples** : un morceau tagué « Jazz; Funk » apparaît dans Jazz et dans
  Funk, partout : liste et pages des genres, filtres, mix, playlists intelligentes,
  fiches morceau, album et artiste. Le point-virgule sépare par défaut ; la barre
  oblique, la virgule et la barre verticale se cochent dans Paramètres → Stockage &
  données (#58).
- **Bibliothèques existantes** : rien ne change sans votre accord. Au premier
  lancement, un écran montre les tags concernés et leur résultat avant de séparer,
  séparateur par séparateur ; « Garder comme avant » laisse les genres entiers. Une
  nouvelle installation sépare d'office et ne voit jamais cet écran.
- Les règles « Genre est » des playlists intelligentes portant sur un genre combiné
  gardent leurs morceaux après la séparation.
- La liste des genres s'ouvre bien plus vite sur les grandes bibliothèques.

### Corrections
- « Ajouter à une playlist » dans le menu « … » d'un morceau ou d'une collection
  ouvre de nouveau la liste des playlists (#57).

## [0.5.1] - 2026-12-05

L'accueil se compose à la main, l'onglet Années passe en grille comme les genres,
et les retours sur la 0.5.0 sont corrigés : plantage en agrandissant une pochette,
avatar du profil, menu d'un morceau coupé, titres vietnamiens rangés en fin de liste.

### Nouveautés
- **Accueil personnalisable** : le bouton « Personnaliser » de l'accueil montre
  chaque bloc (reprendre l'écoute, pour vous, vos mix, décennies, playlists, genres,
  ajouts et écoutes récents) avec un interrupteur pour l'afficher ou le masquer et
  des flèches pour changer son ordre ; « Terminé » revient à l'accueil.
- **Années en liste ou en grille** : comme l'onglet Genres, l'onglet Années propose
  une liste (les décennies et leurs années, sans les albums) ou une grille où chaque
  décennie et chaque année a sa vignette ; un clic ouvre sa page.
- **Dossiers** : en mode sélection, les dossiers de la racine se cochent eux aussi.

### Corrections
- Agrandir une pochette dans l'éditeur de tags ne fait plus planter l'application
  (#55, merci à @TheDatThai).
- L'avatar choisi sur l'ordinateur s'affiche dans la pastille du profil, en haut de
  la fenêtre (#55).
- Le menu « … » d'un morceau défile quand il manque de place, au lieu d'être coupé
  (#55).
- Les titres qui commencent par une lettre accentuée (« Đ », « É », « Ł »…) sont
  rangés avec leur lettre, et non plus à la fin de la liste ; le tri des morceaux
  déjà en bibliothèque est recalculé au premier lancement (#56, merci à @TheDatThai).
- La colonne Note garde la place de ses cinq étoiles.
- « Vérifier les artistes », lancé depuis Réglages → Stockage & données, montre sa
  progression comme depuis la bibliothèque.
- Une ligne cochée reste marquée quand la souris passe dessus.

## [0.5.0] - 2026-12-04

RustMusic devient une application native. Toute l'interface est réécrite en Rust
avec karbon-ui, sans moteur web : l'installeur Windows passe d'environ 24 Mo à
18 Mo, et le lecteur, la bibliothèque, l'atelier de tags et le réseau restent ceux
de la 0.4.4. Vos bibliothèques, playlists, écoutes et réglages sont repris tels
quels ; au premier lancement, la base de la 0.4 est copiée à part
(`rustmusic.db.0.4.bak`) pour pouvoir y revenir.

### Nouveautés
- **Petit lecteur depuis l'icône** : un clic sur l'icône de la zone de
  notification (Windows) ou de la barre des menus (macOS) ouvre le petit lecteur ;
  sous Linux, le menu de l'icône montre le morceau en cours et les commandes de
  lecture.
- **Recherche rapide en sections** : meilleur résultat, puis artistes, albums,
  morceaux et compositeurs, classés par pertinence ; flèches du clavier pour s'y
  déplacer.
- **Avatars de profil** : douze icônes musicales sur la couleur du profil, ou
  une image choisie sur l'ordinateur ; l'avatar apparaît partout.
- **Rechercher les mises à jour** (Réglages → Général) : la vérification au
  démarrage peut être coupée ; ce que RustMusic envoie sur le réseau est décrit
  dans la [politique de confidentialité](https://rustmusic.dev/privacy).

### Installation
- **macOS** : application signée et notarisée par Apple, elle s'ouvre sans
  avertissement ; un seul .dmg pour les Mac Apple Silicon et Intel (macOS 11 et
  plus).
- **Linux** : .deb, .rpm et AppImage ; fenêtre aux coins arrondis sous Wayland.
- **Lancement au démarrage** à nouveau actif sous Windows, macOS et Linux.

### Corrections
- Le fichier de configuration est écrit d'un seul coup : un arrêt brutal ne fait
  plus repartir sur le volume et la sortie par défaut.
- Sur une machine virtuelle de 4 cœurs ou plus, le profil audio automatique ne
  retarde plus le volume et la pause d'une demi-seconde.

### Depuis la bêta 15
- **Synchronisation Emby et Jellyfin en quelques secondes** : le bouton Synchroniser ne relit
  plus tout le catalogue du serveur, seulement les morceaux ajoutés, retagués ou déplacés
  depuis la dernière fois. Sur une bibliothèque de 72 000 morceaux sans changement, elle
  passe de six minutes à moins d'une seconde. Les favoris changés depuis un autre appareil
  sont relus à part. La synchronisation complète, qui retire les morceaux supprimés du
  serveur, a lieu la première fois puis au moins une fois par semaine. Merci à @backtracker
  (#54).

### Depuis la bêta 14
- **Synchronisation Emby bloquée** : derrière certains proxys, Emby refusait les écoutes et
  favoris envoyés sans corps (HTTP 400) ; l'action restait en attente et faisait échouer
  chaque synchronisation de la bibliothèque. Les envois partent avec un corps vide `{}`, un
  refus définitif (4xx) n'est plus retenté, et une action en attente qui échoue n'empêche
  plus la synchronisation. Le message du serveur est gardé dans le journal.
- **Craquements sur les gros fichiers Hi-Res** (FLAC 192 kHz de 150 Mo, sortie exclusive) :
  le morceau décodé est réservé en mémoire d'après sa durée au lieu de grandir par
  recopies, la lecture attend un quart de seconde d'avance avant de passer sur lui, et un
  morceau d'un serveur démarre avec jusqu'à 5 s de flux d'avance.
- **DAC gardé entre deux morceaux d'un serveur** : la sortie exclusive le garde jusqu'à
  30 s quand le morceau suivant est annoncé, au lieu de le rendre et de le rouvrir.
- **Fichier tronqué près de la fin** : il se termine proprement au lieu d'une erreur de
  lecture ; un téléchargement plus court que sa taille annoncée n'entre plus dans le cache.
- **Titres likés** : la liste s'ouvre bien plus vite sur une grande bibliothèque (6 s sur
  72 000 morceaux). Merci à @backtracker (#53).
- **Lettres polonaises, tchèques, cyrilliques** : un tag écrit en code page Windows mais
  annoncé en ISO-8859-1 (vieux logiciels de tags) s'affiche correctement : « Finał » au lieu
  de « Fina³ », « Кино » au lieu de « Êèíî », « Don’t » au lieu d'un caractère invisible.
  Les fichiers concernés sont relus au prochain rescan. Merci à @pdg-31415 (#52).
- **Afficher dans le dossier, Copier le chemin** : le menu du clic droit d'un morceau local
  (albums, genres, listes, recherche) ouvre l'explorateur de fichiers sur le fichier ou
  copie son chemin. Merci à @pdg-31415 (#51).

### Depuis la bêta 13
- **Langue du système au premier lancement** : RustMusic démarre dans la langue de
  Windows, macOS ou Linux quand il la connaît, sinon en anglais (il démarrait en
  français). Un choix fait dans Réglages → Général reste prioritaire.
- **Playlists intelligentes au hasard** : le tirage reste le même d'une ouverture à
  l'autre (« Jamais écoutés » ne change plus après un détour par l'accueil) ; le
  bouton « Nouveau tirage » en refait un. Merci à @liftarn (#50).

### Depuis la bêta 12
- **RustMusic Server** : nouveau type de serveur, dans son propre bloc en tête de
  Réglages → Serveurs. Les serveurs du réseau local y apparaissent d'eux-mêmes, prêts à être
  connectés d'un clic ; la fenêtre « Connecter RustMusic Server » guide en deux étapes (le
  serveur, puis le code, mis en forme au fil de la frappe et envoyé dès le dernier
  caractère). On s'y connecte avec le code d'appairage affiché par le serveur (Réglages ›
  Applications mobiles › Connecter un appareil), le lien de son QR code collé tel quel, ou
  par identifiant et mot de passe, double authentification comprise. Aucun mot de passe
  n'est gardé : l'ordinateur reçoit sa propre session, visible et révocable dans les
  appareils connectés du serveur, et fermée quand on retire le serveur de RustMusic. Un
  compte à plusieurs profils d'écoute choisit le sien.
  - **Lecture fidèle** : RustMusic annonce ce qu'il décode (FLAC, ALAC, WAV, AIFF, MP3,
    AAC, Vorbis, Opus, DSD) ; ces fichiers arrivent tels quels, hi-res et DSF/DFF compris.
    Le reste (pistes d'images SACD, APE, WavPack, WMA, DTS…) est converti sans perte en
    FLAC par le serveur. Qualité réduite au choix : AAC 320, 192 ou 128 kbit/s.
  - **Hors ligne** : les morceaux gardés passent par le cache des conversions du serveur
    (taille connue, téléchargement repris après une coupure).
  - **Tout remonte au serveur** : favoris, notes, écoutes (compteur du serveur) et
    playlists, y compris ce qui a été fait hors connexion.
  - **Adresse qui change** (DHCP) : le serveur est retrouvé sur le réseau par son
    identifiant, sans rien ressaisir.
- **Onglet « Serveurs » dans les réglages** : RustMusic Server, Subsonic/Navidrome, Jellyfin,
  Emby et DLNA ont leur propre onglet, entre « Réseau & DLNA » et « Écoute en ligne » ; ils
  étaient rangés dans « Stockage & données ».
- **« Ajouter un serveur » redessiné** (Subsonic, Jellyfin, Emby, DLNA) : les types à gauche,
  le formulaire à droite, mot de passe ou clé d'API au choix, mot de passe affichable ;
  Entrée se connecte, Échap annule.
- **Synchroniser un serveur** : sur une bibliothèque de serveur, le pied de la barre latérale
  indique sa dernière synchronisation (et non plus « Jamais scannée ») ; ses deux boutons
  synchronisent tout le serveur et ouvrent ses bibliothèques. Une bibliothèque apparue sur le
  serveur est proposée d'elle-même, cochée et marquée « Nouvelle » ; le bouton « Synchroniser »
  des réglages fait de même. Une bibliothèque ajoutée pendant une autre synchronisation attend
  son tour au lieu de rester vide.
- **Source par défaut** : la source affichée suit la bibliothèque ouverte. Une bibliothèque de
  serveur choisie par défaut ouvre donc ce serveur au démarrage (la barre latérale indiquait
  « Cet ordinateur »). Un rescan ou une synchronisation ne ramène plus à la bibliothèque par
  défaut.
- **Profils redessinés** : « Qui écoute ? » montre de grandes tuiles à la couleur de chaque
  profil, et « Gérer les profils » passe toutes les tuiles en modification. La fenêtre
  « Modifier le profil » se lit en deux volets : l'aperçu à gauche, nom, avatar (initiale ou
  icône) et couleur à droite. Couleurs plus foncées pour qu'une initiale blanche reste lisible ;
  les profils existants passent à la teinte voisine.
- **Retirer un serveur ou une grande bibliothèque** ne prend plus de longues secondes
  (jusqu'à une demi-minute pour 10 000 titres) : index ajoutés là où SQLite relisait des
  tables entières à chaque morceau supprimé, doublons d'index retirés.
- **Pavé tactile sous Linux (Wayland)** : le défilement continue sur son élan quand on
  lève les doigts et ralentit jusqu'à l'arrêt, comme dans Firefox ; un geste ne s'arrête
  plus net. Un nouveau geste ou un clic arrête l'élan.
- **Morceau coupé au milieu** : une erreur de lecture passagère (disque qui se réveille,
  fichier en cours de synchronisation) faisait passer au morceau suivant. La lecture reprend
  désormais là où elle en était ; si elle s'arrête vraiment, le journal dit où et pourquoi.
- **DAC USB en sortie exclusive (Windows)** : le 24 bits est aussi proposé packé sur 3 octets,
  et le 32 bits avant le repli en 16 bits. Un DAC qui n'acceptait que ces formes passait en
  16 bits, et en DSD il était jugé incapable de DoP : le DSD était converti en PCM au lieu
  d'arriver tel quel. Merci à @backtracker (#49).

### Depuis la bêta 11
- **Emby** : les écoutes sont de nouveau comptées (Emby refusait la date envoyée), les
  paroles intégrées aux morceaux s'affichent, et un favori est envoyé sous une forme
  acceptée par toutes les versions d'Emby. Merci à @backtracker pour son signalement
  détaillé (#47).
- **Écoute suivie par Jellyfin et Emby** : début, position et fin d'écoute sont transmis
  sous une même session, y compris pour les morceaux enchaînés sans blanc ; le module
  Playback Reporting d'Emby et l'historique de Jellyfin voient où l'écoute s'est arrêtée.
  Le « en cours » d'un serveur Subsonic part aussi pour les morceaux enchaînés.
- **Likes d'un serveur** : un like qui attend encore d'être envoyé n'est plus effacé par la
  synchronisation suivante.
- **Sélection des albums, artistes, compositeurs, genres, playlists et dossiers** : en mode
  « Sélectionner », un clic coche la carte au lieu de l'ouvrir ; « Lire », « File »,
  « Playlist », « Tags » et « Atelier » agissent sur tous leurs morceaux. Le bouton
  « Sélectionner » apparaît aussi dans l'onglet Compositeurs.
- **Sélection plus visible** : une ligne cochée prend un fond vert, une carte cochée un cadre
  vert et une coche ; la barre d'actions suit le thème clair.
- **Mises à jour bêta au choix** : sous « Rechercher les mises à jour », « Inclure les
  versions bêta » (activé sur une bêta, coupé sur une version stable).
- **Grille ou liste retenue** : l'affichage choisi est gardé après un redémarrage.
- **Listes de choix des réglages** (langue, seuil d'écoute, version en double) aux couleurs
  du thème clair.
- **Lecteur rétractable** : un bouton en haut à droite du lecteur le réduit à une vignette
  en bas à gauche (pochette, titre, lecture/pause, progression) ; les pages récupèrent la
  place. L'état est retrouvé au redémarrage.
- **Contrôles multimédia de Windows** : le panneau du système et les touches média
  pilotent de nouveau RustMusic (la 0.5 ne les activait jamais sous Windows).
- **Interface en chinois simplifié** (简体中文), dates, durées et temps écoulés compris.
  Merci à @backtracker pour sa proposition (#48).
- **Libellés de l'accueil** (titres, albums, artistes) et « Cet ordinateur » traduits : ils
  restaient en français dans les autres langues. Signalé par @backtracker (#48).
- **« Éditer les tags » d'un dossier** : l'atelier s'ouvre avec les fichiers du dossier au
  lieu d'une page blanche. Plus largement, une page ouverte au retour d'une tâche (atelier
  après la vérification des fichiers, podcast après un abonnement…) se charge bien.

### Depuis la bêta 10
- **Serveurs Emby** : Emby rejoint Subsonic, Jellyfin et DLNA dans « Ajouter un serveur ».
  Connexion par identifiant et mot de passe (seul le jeton de session est gardé) ou par clé
  d'API ; bibliothèques, lecture, favoris, écoutes et playlists, comme pour Jellyfin. Merci
  à 戴华荣, qui en a proposé une première version (#46).
- **Cœur d'un album ou d'un artiste** : il demande confirmation, avec le nombre de titres
  concernés. S'il reste des titres à aimer, seuls ceux-là sont ajoutés ; quand tout est
  déjà aimé, il propose de tout retirer. Un clic n'efface plus sans prévenir les choix faits
  titre par titre (#45).

### Depuis la bêta 9
- **Compilations** : les pistes d'un album suivent l'ordre du disque, et non plus celui
  de leurs artistes ; vaut aussi pour la lecture de l'album et le serveur DLNA (#43).
- **Lecture aléatoire** : le bouton mélange de nouveau la file (le morceau en cours en tête)
  et rend l'ordre d'origine quand on le coupe ; une liste lancée en aléatoire part mélangée
  (#44).
- **Reprise et historique** : la position de lecture est de nouveau enregistrée ; « Reprendre
  la lecture » repart où l'on s'était arrêté, et un épisode de podcast reprend à sa position.
- **Compteur d'écoutes** : un morceau compte au seuil choisi (« Compter un morceau comme
  écouté »), et non plus dès qu'il démarre ; les morceaux enchaînés sans blanc entrent aussi
  dans l'historique et les compteurs.
- **ListenBrainz et Last.fm** : « en cours d'écoute » et écoutes de nouveau envoyés.
- **Contrôles multimédia du système** (panneau Windows, MPRIS, À l'écoute de macOS) et
  touches multimédia de nouveau actifs ; le réglage s'applique sans redémarrer.
- **Lancement** : « Lancer la lecture au démarrage » et les commandes `/play`, `/pause`,
  `/next`… passées au premier lancement fonctionnent ; `/pause` ne relance plus une lecture
  en pause.
- **Lecture sans blanc** : le réglage s'applique tout de suite, sans redémarrer.
- **Boutons rebranchés**, qui ne faisaient plus rien depuis la 0.5 :
  - abonnements aux podcasts : import et export OPML ;
  - sauvegarde des réglages et playlists : export, et import précédé de son aperçu (morceaux
    retrouvés, introuvables, remplacement des playlists du même nom) ;
  - playlists : import de listes .m3u et export d'une playlist en .m3u8 ;
  - pochette d'album choisie sur le disque ;
  - éditeur de tags : ajouter ou remplacer une image ; pochette commune de l'édition
    multiple ;
  - « Ajouter à la file » et « Enregistrer en playlist » des mix de « Pour vous » ;
  - « … » d'un morceau dans les résultats de recherche ;
  - copie du chemin (lecteur, album, fiche du morceau), de l'adresse du serveur DLNA et
    d'un titre passé à la radio ;
  - « Redémarrer maintenant » (Réglages › Apparence) retrouve son icône.
- **Radio dans le lecteur** : la barre du lecteur, le mini-lecteur et le lecteur de la zone
  de notification montrent de nouveau la station, le titre annoncé et le direct ; après une
  pause, « Revenir au direct » rattrape le retard. Précédent et Suivant passent d'une radio
  favorite à l'autre, l'étoile l'ajoute ou la retire des favorites, et le panneau multimédia
  du système affiche la station. Les titres passés à l'antenne sont de nouveau notés dans
  l'historique. Un flux perdu ne lance plus la file musicale.
- **Podcasts** :
  - vitesse de lecture réglable pendant l'écoute, retenue pour l'émission, avec le temps
    restant et le temps gagné ;
  - chapitres : la liste, le chapitre en cours sous le nom de l'émission, chapitre
    précédent et suivant ;
  - les cartes « À écouter » retrouvent leur menu (clic droit ou « … ») : retirer
    l'émission de la liste, marquer comme écouté, ouvrir l'émission.
- **Menus** : les séparateurs des menus des morceaux, playlists, podcasts et radios se voient
  de nouveau en thème clair.
- **Portrait d'un artiste** : « Changer de portrait… » revient dans le menu « … » de la fiche
  et le clic droit d'un artiste : une image du disque, un portrait trouvé sur Deezer ou
  Wikipédia, ou retirer le portrait. Les portraits téléchargés en lot apparaissent au fur et
  à mesure, sans recharger la page.
- **Hors ligne (serveurs)** :
  - « Garder hors ligne » / « Ne plus garder hors ligne » reviennent dans le menu d'un morceau
    de serveur, et « Garder hors ligne » dans le menu d'un album, d'un genre ou d'un
    compositeur d'une bibliothèque de serveur ;
  - les morceaux de serveur retrouvent leur nuage : gardé hors ligne, en attente, ou rouge
    quand le serveur ne répond pas ; un morceau qui ne se lira pas, serveur éteint, est grisé ;
  - Réglages › Serveurs : l'espace pris hors ligne et « Tout retirer » ;
  - les téléchargements en attente reprennent au lancement, et chaque morceau téléchargé ne
    recharge plus toutes les données du profil ;
  - « Modifier les tags » n'est plus proposé sur un morceau ou un album de serveur.
- **Export automatique des playlists** : le groupe revient dans Réglages › Stockage (dossier,
  format .m3u8 ou .m3u, chemins relatifs, playlists exportées, « Exporter maintenant » et son
  bilan), ainsi que l'interrupteur « Export auto » du menu d'une playlist. Les playlists
  cochées se réécrivent de nouveau d'elles-mêmes : au lancement, après une modification,
  après un scan.
- **Tags à corriger** : l'inventaire de la bibliothèque revient, depuis le menu « … » de la
  barre latérale. Morceaux introuvables (sans titre, artiste ou album), incohérences
  d'album, doublons, champs incomplets et formats non réinscriptibles, rangés par gravité ;
  un clic verse les fichiers concernés dans l'atelier, et en sortir ramène à l'inventaire.
  - L'analyse ne trouvait plus aucun morceau depuis le passage à la nouvelle base.
  - Les M4A ne sont plus comptés parmi les formats non réinscriptibles.
- **Récupération des pochettes et des portraits** : l'avancement s'affiche dans la barre
  d'état (compteur, barre, album ou artiste en cours, bouton pour arrêter) et dans le menu
  « Gérer ». Les pochettes apparaissent au fil de l'eau, et un avis donne le bilan à la fin
  (ou dit qu'il n'y avait rien à chercher). Rien ne se voyait jusqu'au rechargement final.
- **SACD multicanal en DoP sur un DAC stéréo** : un DSD à plus de deux canaux (5.0, 4.1,
  5.1…) passe de nouveau en DSD natif quand le DAC ne prend que la stéréo. Converti en PCM,
  mélangé en stéréo puis réencodé en DSD au même débit par un modulateur sigma-delta
  d'ordre 5, il part en DoP au lieu de tomber en PCM 48 kHz. Le lecteur l'indique : ce
  n'est plus du bit-perfect, le flux étant recalculé.
- **DSD au format DFF en DoP** : l'ordre des bits de chaque octet était inversé (aigus
  bruités) ; il est rétabli.
- **Ouvrir le dossier du morceau (Windows)** : l'icône de dossier de la barre du lecteur
  ouvre de nouveau l'Explorateur sur le fichier quand son chemin contient des espaces.
- **Fenêtre « Colonnes affichées »** : ses deux listes défilent de nouveau ; on ne
  pouvait plus atteindre les colonnes du bas.
- **Bit-perfect sous Linux (DAC USB)** : quand PipeWire met quelques secondes à rendre la
  carte, la lecture attend qu'elle se libère au lieu d'échouer au bout de 0,6 s.
- **Notifications de bureau** : le réglage Réglages › Général › Notifications agit de
  nouveau. Chaque nouveau morceau s'annonce (titre, artiste, pochette) dans le centre de
  notifications de Windows, de Linux ou de macOS, la notification suivante remplaçant la
  précédente.
- **DoP sous Linux et macOS** : l'interrupteur DoP de la fenêtre de son du lecteur n'exige
  plus la sortie exclusive, qui n'est nécessaire que sous Windows.
- **Fonds flous** : le réglage « Pré-calculés / En direct » disparaît d'Apparence ; le flou
  est désormais rendu par la carte graphique et ce choix n'avait plus d'effet.
- **Formats non réinscriptibles (WAV, AIFF, Opus…)** : « Modifier les tags » n'est plus
  proposé sur ces morceaux (menu « … », fiche du morceau). La sélection et les dossiers
  n'envoient plus que les fichiers réinscriptibles vers l'éditeur et l'atelier, et
  indiquent combien ont été écartés.
- **Retirer un morceau d'une playlist ou de l'historique** : le menu « … » d'un morceau
  propose de nouveau « Retirer de la playlist » (hors playlist intelligente) et, dans
  Récemment joués, « Retirer de l'historique ». Aucune des deux actions n'était plus possible.
- **Artistes multiples vérifiés après chaque scan** : le réglage de Réglages › Stockage agit
  de nouveau. À la fin d'un scan ou d'un import, les nouveaux noms douteux sont vérifiés en
  arrière-plan, et le bilan ne s'ouvre que s'il y a des noms à revoir. Après une
  vérification, les artistes séparés apparaissent tout de suite dans la bibliothèque.
- **Compositeurs en liens** : sur la fiche d'un morceau et dans la colonne « Compositeur »
  du tableau, un tag à plusieurs noms (« Steven Tyler, Joe Perry ») donne de nouveau un
  lien par compositeur, découpé comme la liste des compositeurs. La fiche menait jusque-là
  vers une page « Steven Tyler, Joe Perry » vide, et la colonne n'était pas cliquable.
- **Dossier inaccessible au scan** : l'application le dit de nouveau, au lieu de le sauter
  en silence (partage réseau non monté ou disque débranché ; ses morceaux sont conservés).
  Sous Linux, si le partage a été remonté sous un autre nom, elle propose de suivre le
  nouveau montage et rescanne, sans perdre morceaux, playlists ni favoris.
- **Fichiers renommés au rescan** : le titre et l'artiste servent de nouveau à confirmer qu'un
  fichier disparu et un nouveau fichier sont bien le même morceau (seule la durée était
  encore comparée).

### Depuis la bêta 8
- **Lecture sans blanc de retour** : depuis la 0.5, le morceau suivant n'était plus annoncé
  au moteur ; il est de nouveau préchargé pour un enchaînement sans coupure, et mis en
  attente sur un lecteur réseau qui enchaîne alors lui-même.
- **Lecteurs UPnP (WiiM…)** : une connexion neuve par commande, une commande coupée par
  le lecteur est renvoyée une fois, délai porté à 10 s ; un lecteur qui ne répond plus est
  recherché sur le réseau et repris à sa nouvelle adresse, sans redémarrer RustMusic ; le
  passage à la piste suivante laisse au lecteur le temps d'enchaîner lui-même ; le journal
  suit ses états et précise la cause d'un échec (#42).

### Depuis la bêta 7
- **Grandes bibliothèques** : artistes similaires, comptage et lettres de la page Morceaux
  et passage de fin de scan nettement plus rapides (de 3 à 20 fois sur 160 000 morceaux) ;
  l'ancien index de compatibilité 0.2.4 n'est plus retenté à chaque lancement (#41).
- **Sortie exclusive sous Linux** : les cartes qui n'acceptent que le 24 bits packé ou le
  big-endian (M-Audio Audiophile USB : S16_BE, S24_3BE) jouent en bit-perfect au lieu de
  retomber en partagé à 48 kHz ; le journal dit pourquoi chaque format est refusé (#40).

### Depuis la bêta 6
- **Paroles traduites** : dans un fichier LRC, les lignes sans horodatage qui suivent
  une ligne horodatée s'affichent sous elle, en plus petit, dans le panneau des
  paroles et le petit lecteur.
- **Paroles du fichier d'abord** : les paroles intégrées aux tags (USLT, LYRICS, ©lyr…)
  sont lues, et elles comme le `.lrc` posé à côté passent avant LRCLIB, même si LRCLIB
  avait déjà répondu ; une version synchronisée l'emporte sur du texte brut.
- **AppImage sous Wayland** : elle ne se ferme plus une seconde après l'ouverture sur les
  compositeurs récents (Hyprland, GNOME, KDE) ; elle prend la bibliothèque Wayland du
  système au lieu d'en embarquer une ancienne.
- **Bouton « … » des fiches** : sur les fiches morceau, album, artiste, genre, compositeur
  et période, il ouvre enfin son menu (lire, ajouter à la file, à une playlist…), comme
  sur les cartes et les lignes d'artistes et de genres.
- **Atelier de tags** : les menus de la barre du haut et des colonnes passent au-dessus
  du tableau au lieu d'être cachés dessous.

### Depuis la bêta 5
- **Thème clair** : listes déroulantes des réglages, menu « Gérer » et choix de la
  bibliothèque sur fond clair ; chiffres de l'en-tête des pages lisibles ; barre de
  défilement visible ; pastilles de « Comprendre le son », barre de sélection et
  bulles de mise à jour et de soutien lisibles ; carte « Récemment joués » de l'accueil
  sur fond clair.
- **Nouveautés** : le mégaphone de la barre de titre revient pendant les bêtas, et
  reste là pour revoir les annonces même quand une version n'en apporte pas.
- **Morceaux** : un double-clic sur une ligne lance la lecture (sans « Lecture au
  simple clic ») ; les colonnes qui ne tiennent pas dans la fenêtre défilent en
  largeur, sur la page Morceaux comme dans les fiches.
- **Barre du lecteur** : le titre, l'artiste, l'album et l'année mènent à leur fiche.
- **Sourdine** : un second clic rend le volume d'avant.
- **Dossiers** : « Sélectionner » coche les fichiers du dossier, « Éditer les tags »
  les ouvre dans l'atelier.
- **Onglet Playlists** de retour quand il est coché dans l'apparence.
- **Fenêtre** : agrandie ou en plein écran, elle se rouvre ainsi.

### Depuis la bêta 4
- **Bibliothèque rescannée en boucle** avec « Scanner au lancement » activé : chaque
  fin de scan en relançait un autre, et les listes d'artistes et d'albums se vidaient
  puis se remplissaient sans arrêt. Le scan ne part plus qu'une fois, au lancement.
- **Albums passés sous « Various Artists » après un rescan** : quand le nom d'un
  artiste changeait dans les tags (par exemple les MP3 relus par leurs tags complets
  depuis la bêta 2), son album était pris pour une compilation et l'artiste n'avait
  plus d'album. À la fin du scan, un album dont toutes les pistes ont le même artiste
  lui revient.
- **File d'attente aux anciens titres** : après un rescan, les morceaux de la file
  prennent les titres et artistes relus dans leurs tags.

### Depuis la bêta 2
- **« Une migration déjà appliquée a été modifiée depuis »** au lancement : une base
  créée par une autre compilation de RustMusic pouvait être refusée pour une simple
  différence de fins de ligne dans les scripts de mise à jour. Elle est maintenant
  acceptée et réalignée.
- **Lecteurs réseau introuvables** (UPnP/DLNA, AirPlay) : le menu de sortie ne
  lançait pas la recherche et ne listait aucun appareil. Les lecteurs réapparaissent
  sous les sorties locales ; le morceau en cours reprend sur l'appareil choisi au même
  endroit, et revient sur l'ordinateur quand on rechoisit une sortie locale.
- **WAV, AIFF, Opus et AAC absents de « Lire un fichier »** : la fenêtre d'ouverture
  ne proposait que six formats, et l'import de fichiers huit. Elles proposent
  maintenant tous les formats que le lecteur sait lire, comme le scan des dossiers.

### Depuis la bêta 1
- **Lettres accentuées remplacées par « ? » dans les MP3** (vietnamien, polonais,
  tchèque…) : un MP3 qui porte, en plus de ses tags complets, un vieux bloc ID3v1 en
  fin de fichier était lu par ce bloc, limité à l'alphabet latin de base et à 30
  caractères, sans pochette ni Replay Gain. Les tags complets passent maintenant en
  premier ; les MP3 sont relus à la prochaine analyse de la bibliothèque.
- **Morceaux de serveur coupés au bout de quelques secondes** (Navidrome, Subsonic,
  Jellyfin, podcasts) : un morceau lu pendant son téléchargement pouvait se croire
  fini dès qu'il rattrapait le téléchargement, et la lecture passait au suivant. Il
  attend maintenant la suite.
- **Pochettes illisibles** : certains éditeurs de tags laissent un octet en trop
  devant l'image intégrée au fichier, et la pochette ne s'affichait pas. Elle est
  maintenant lue, et celles déjà enregistrées sont réparées à leur prochain
  affichage, sans rescanner.
- **Son qui grésille en sortie exclusive (bit-perfect) sous Windows** sur certains
  appareils USB (enceintes Creative Pebble V3) : la sortie imposait des blocs de
  20 ms que ces appareils ne suivent pas. Elle prend maintenant la durée annoncée par
  la carte son (10 ms le plus souvent), avec la priorité audio de Windows.
- **Plantage au démarrage sous Linux** : si RustMusic s'arrête net alors que la
  fenêtre est dessinée par la carte graphique, le démarrage suivant passe
  automatiquement au rendu par le processeur. Un message l'indique dans Réglages →
  Apparence → Options expert, où choisir « GPU » permet de réessayer.
- **Diagnostic des plantages** (Linux, macOS) : le journal note la version, le
  système, la session (Wayland ou X11) et la carte graphique à chaque lancement. Un
  plantage y laisse sa cause et la liste des fonctions en cours, et les messages
  des bibliothèques graphiques vont dans `logs/stderr.log`.

## [0.4.4] - 2026-11-13

Les playlists s'emportent : cochées, elles s'écrivent toutes seules en .m3u8
avec des chemins relatifs, prêtes à copier sur une clé ou un téléphone. Le
portrait d'un artiste se choisit (fichier, Deezer, Wikipédia), les tags
modifiés mettent enfin la bibliothèque à jour, et une série de retouches
suit les retours : tout sélectionner, menus qui ne sortent plus de la
fenêtre, pages de détail sur toute la largeur, panneau des tags élargissable.

### Playlists
- **Export automatique** (pour une clé USB ou un téléphone) : interrupteur
  « Export auto » dans le menu « … » d'une playlist, ou liste des playlists
  avec leur interrupteur dans Réglages → Stockage & données, où se choisit
  le dossier. Elle s'écrit en .m3u8 (ou .m3u) avec des
  chemins relatifs (« ../Muse/01.flac ») qui restent valables une fois la
  musique copiée. Le fichier suit la playlist : réécrit quelques secondes
  après une modification, après un scan et au démarrage (playlists
  intelligentes comprises), seulement si son contenu change ; renommée,
  supprimée ou décochée, l'ancien fichier est retiré (#16, suggestion de
  lprobsth).

### Interface
- **Tout sélectionner** : en mode sélection, un bouton coche d'un clic tous
  les morceaux de la vue (onglet Morceaux, album, artiste, genre, période,
  compositeur, playlist, dossier) ; il devient « Tout désélectionner » dès
  que quelque chose est coché. Dans l'onglet Morceaux, il prend toute la
  liste filtrée, pas seulement les morceaux déjà chargés (suggestion de
  miguelmonfortenicolas).
- **Page d'un compositeur** : les interprètes sont annoncés (« Interprété
  par »), « Sa page d'artiste » porte une icône pour ne plus être pris pour
  un nom de plus, et une pastille « +n » mène à tous les interprètes quand
  il y en a plus de trois (#26, suggestion de miguelmonfortenicolas).
- **Portrait d'un artiste au choix** : menu « … » d'un artiste (page, grille
  ou liste) → « Changer de portrait… ». Une fenêtre montre le portrait
  actuel en grand et propose une image du disque, ou un choix parmi les
  résultats de Deezer et de Wikipédia (recherche modifiable, aperçu avant de
  valider) ; le portrait peut aussi être retiré. Le choix est gardé : la
  recherche automatique sur Deezer ne revient que sur les artistes sans
  portrait (#24, suggestion de miguelmonfortenicolas).
- **Atelier des tags, panneau de droite** : les champs pleine largeur
  (titre, artiste, album, compositeur, commentaire…) reviennent à la ligne
  au lieu de défiler, si bien qu'une liste de dix interprètes se lit d'un
  coup d'œil ; le panneau s'élargit en tirant son bord gauche, et garde sa
  largeur (double-clic : largeur d'origine). #23, suggestion de
  miguelmonfortenicolas.
- **Coins arrondis sous macOS** : la fenêtre a enfin les coins arrondis et
  l'ombre des autres applications. Avec le style de boutons « Système » ou
  « macOS », ce sont les vrais boutons de macOS, à gauche de la barre (menu
  de disposition au survol du vert, plein écran natif) ; les styles Windows
  et Linux gardent leurs boutons dessinés (#32, suggestion de
  miguelmonfortenicolas).

### Corrections
- **Menus du clic droit hors de la fenêtre** : le menu d'un album ou d'un
  morceau ouvert en bas de la page restait coupé ou passait sous le contenu,
  surtout une fois « Changer de pochette » ou « Ajouter à une playlist »
  déplié. Il remonte désormais juste assez pour rester entièrement visible
  (#28, signalé par miguelmonfortenicolas).
- **Pages de détail sur grand écran** : sur les pages d'un album, d'un
  artiste, d'un genre, d'une période, d'un compositeur, d'un morceau et
  d'un podcast, le contenu s'arrêtait à 1 400 px et laissait « Sélectionner »
  et le choix de vue au milieu de l'écran. Elles occupent désormais toute la
  largeur, comme les onglets (#25, signalé par miguelmonfortenicolas).
- **Tags modifiés, bibliothèque à jour** : un morceau déjà connu gardait ses
  anciennes valeurs une fois ses tags réécrits (par RustMusic ou un autre
  logiciel), même après un rescan : compositeur, titre, artiste, album,
  numéro. Il reprend désormais ce que dit le fichier, en gardant sa note, ses
  écoutes et ses favoris ; un album resté vide disparaît. Les fichiers
  modifiés depuis leur import sont relus au prochain rescan (#22, signalé
  par miguelmonfortenicolas).
- **macOS redemandait l'accès au Bureau à chaque lancement** quand une
  bibliothèque s'y trouvait : l'application n'était pas signée dans son
  ensemble, et macOS ne pouvait pas retenir l'autorisation. Elle l'est
  désormais, et la demande explique pourquoi RustMusic lit ces dossiers
  (Bureau, Documents, Téléchargements, disques externes, partages réseau).
  L'autorisation sera encore redemandée une fois après chaque mise à jour
  (#31, signalé par miguelmonfortenicolas).

## [0.4.3] - 2026-11-03

Les noms qui réunissent plusieurs artistes (« Chris Brown/Nicki Minaj »)
deviennent enfin des artistes séparés, sans casser les groupes comme
« AC/DC » : chaque cas douteux est vérifié auprès du tag `ARTISTS` ou de
MusicBrainz, en direct, et tout reste annulable. Les champs de saisie ont un
focus plus net, le bouton jour / nuit retient enfin son choix, les grands
titres ne rognent plus le bas des lettres et l'icône macOS a enfin la taille
des autres.

### Bibliothèque
- **Artistes multiples** (Réglages → Stockage & données, ou menu « … » d'un
  artiste) : « Chris Brown/Nicki Minaj » ou « Billie Eilish & Khalid »
  deviennent deux artistes, tandis qu'« AC/DC », « Simon & Garfunkel » ou
  « Florence + The Machine » restent un seul groupe. Chaque nom douteux
  (virgule, barre, « & », « x »…) est vérifié une fois : d'abord le tag
  `ARTISTS` du fichier (Picard, Mp3tag), sinon MusicBrainz (seuls les noms
  d'artistes sont envoyés). Sans réponse sûre, rien ne change et le nom est
  proposé à l'utilisateur. La fenêtre s'ouvre aussitôt et suit la vérification
  en direct (progression, résultats, photos des artistes connus), qui peut
  continuer en arrière-plan ; elle devient ensuite le bilan : séparations,
  chacune annulable, et noms à trancher. Vérification automatique après chaque
  scan en option. Les fichiers ne sont jamais modifiés (suggestion de
  FabiRich).
- **Tag `ARTISTS` lu au scan** : quand il est présent, la liste exacte des
  artistes d'un morceau est utilisée, sans séparateur à deviner.
- **Compositeurs** : l'onglet Artistes bascule entre « Artistes » et
  « Compositeurs » (tag `composer`), et le choix est retenu. Chaque
  compositeur a sa page : ses albums, ses morceaux et ses interprètes ; on y
  arrive aussi depuis la fiche d'un morceau, la colonne Compositeur et la
  recherche, et son menu « … » lit, mélange, met en file ou ajoute à une
  playlist. Les
  listes (« Hans Zimmer, James Newton Howard ») sont séparées, les mentions
  vides de sens (« Various Composers ») écartées. Photos : celle de l'artiste
  du même nom, sinon un portrait Deezer, cherché à l'ouverture de sa page ou
  avec « Images d'artistes » (menu Gérer), sinon deux initiales colorées.
  Bibliothèques locales (suggestion de miguelmonfortenicolas).

### Interface
- **Focus des champs de saisie repensé** : recherches, filtres et formulaires
  s'allument d'un seul tenant (bordure teintée et halo dans la couleur
  d'accent) ; en contraste élevé, un contour net épouse l'arrondi du champ, au
  lieu d'un rectangle tracé autour de la seule zone de texte.

### Corrections
- **Bouton jour / nuit de la barre du haut** : le choix est enregistré et
  retrouvé au redémarrage ; le bouton montre toujours le thème réellement
  affiché, y compris en mode « Système » (signalé par
  miguelmonfortenicolas).
- **Grands titres rognés** : sur les pages d'un artiste, d'un album, d'un
  morceau, d'un genre, d'une playlist et d'un podcast, le bas des lettres
  comme « g », « p » ou « y » n'est plus coupé (signalé par
  miguelmonfortenicolas).
- **Icône sur macOS** : même taille que celle des autres applications dans
  le Dock et le sélecteur ⌘ Tab (marges et ombre de la grille Apple) ;
  signalé par miguelmonfortenicolas.
- **Bouton retour des réglages sur macOS et Linux** : il ramène toujours à
  l'accueil, au lieu de rester parfois sans effet ; sous Windows, il revient
  toujours à la page d'avant (signalé par miguelmonfortenicolas).

## [0.4.2] - 2026-10-31

La vue Dossiers montre ce que contiennent les dossiers (pochettes, titres,
qualité), les tags des fichiers .m4a se modifient enfin, et l'ALAC est
reconnu comme sans perte. Un rescan suit les fichiers renommés au lieu de les
dupliquer, la musique peut repartir dès l'ouverture, et RustMusic se pilote
en ligne de commande comme foobar2000. La page d'un genre s'explore comme
celle d'une année, le compteur d'écoutes se met à jour en direct, et le
moment où un morceau compte comme écouté se règle.

### Dossiers
- **Pochettes des sous-dossiers** : chaque dossier montre les pochettes de ce
  qu'il contient (une mosaïque s'il réunit plusieurs albums), son nombre de
  titres et sa meilleure qualité (« FLAC 24/96 », « DSD128 »). Les fichiers
  montrent leur titre, leur artiste et leur durée plutôt que leur nom de
  fichier, et se lancent d'un bouton au survol. Le libellé « dossier », en
  trop, disparaît (suggestion de miguelmonfortenicolas).
- **Option « Pochettes »** dans la barre d'outils : sans elle, dossiers et
  fichiers sont illustrés (un dossier d'où dépasse un vinyle, un fichier à
  l'étiquette de son format, teinté selon sa qualité).
- **Fil d'Ariane repensé** : le dossier ouvert est mis en avant, les niveaux
  intermédiaires se replient au-delà de quatre, et le contenu du niveau
  (dossiers, fichiers) s'affiche à droite.
- **Barre d'outils sur une seule ligne** : elle ne passe plus à la ligne
  selon le contenu du dossier ; les libellés s'effacent quand la place
  manque.

### Lecture
- **Lancer la lecture au démarrage** (Réglages → Général → Démarrage) : le
  dernier morceau repart tout seul, à la seconde où on l'avait laissé
  (suggestion de FabiRich).
- **Seuil d'écoute réglable** (Réglages → Général → Lecture) : un morceau
  compte comme écouté après 1 minute ou la moitié (comme avant), ou à 25,
  50, 75, 80 ou 90 % de sa durée. Utile pour les longs morceaux, qui
  comptaient au bout d'une minute à peine. Le suivi ListenBrainz garde sa
  propre règle.
- **Commandes de lancement**, à la foobar2000 : `/play`, `/pause`,
  `/playpause`, `/stop`, `/next`, `/prev`, `/show`, `/exit` (ou `--play`,
  `-play`). Si RustMusic est déjà ouvert, la commande lui est transmise sans
  ramener la fenêtre : de quoi piloter la musique depuis un Stream Deck, un
  raccourci, le planificateur de tâches ou un script (suggestion de
  FabiRich).

### Suivi d'écoute
- **Last.fm** (Réglages → Écoute en ligne) : chaque profil relie son compte
  en autorisant RustMusic dans le navigateur, sans jamais donner son mot de
  passe ; ses écoutes y partent avec les mêmes règles que pour ListenBrainz
  (moitié du morceau ou 4 min, morceau en cours en option, envoi différé
  hors connexion). On peut utiliser sa propre clé d'API Last.fm, guide en
  trois étapes à l'appui. Les deux services peuvent être reliés en même
  temps.

### Tags
- **Les fichiers .m4a et .m4b se modifient** (AAC et ALAC) : titre, artistes,
  album, année, genre, commentaire, compositeur, numéros de piste et de
  disque, pochettes. L'audio n'est jamais réécrit ; paroles, ReplayGain,
  MusicBrainz et autres données iTunes sont gardés (signalé par
  miguelmonfortenicolas).
- **Compositeur des .m4a** : rangé par iTunes dans un champ que RustMusic ne
  lisait pas, il s'affiche désormais.
- **Totaux de pistes et de disques** lus dans tous les formats : l'éditeur
  les montrait vides en FLAC et en MP3.

### Bibliothèque
- **ALAC et AIFF reconnus sans perte** : ils étaient affichés « avec perte ».
  Les fichiers déjà importés sont corrigés à la mise à jour ; un rescan
  rafraîchit ensuite leur profondeur exacte (signalé par
  miguelmonfortenicolas).
- **Le rescan retire les fichiers disparus du disque** et **suit les fichiers
  renommés ou déplacés** (même taille, même date, mêmes tags) : plus de
  doublon après un renommage, et la note, les écoutes, les playlists et les
  J'aime sont gardés. Rien n'est retiré si le scan est annulé, si un dossier
  apparaît soudain vide ou sous un sous-dossier illisible (signalé par
  miguelmonfortenicolas).
- **Genres réunis sans tenir compte de la casse** : « Classical » et
  « classical » ne font plus qu'un, dans la liste, les mix, les statistiques
  et le filtre des albums (signalé par miguelmonfortenicolas).

### Interface
- **Page d'un genre comme celle d'une année** : un sélecteur Albums /
  Morceaux / Artistes remplace les sections empilées ; plus besoin de
  descendre sous les albums et les artistes pour atteindre les titres. Le
  choix se garde dans l'adresse, et les albums se trient par année, titre
  ou artiste.
- **Compteur d'écoutes à jour en direct** : dans les listes de morceaux et
  sur la fiche d'un morceau, le nombre d'écoutes et la dernière écoute
  changent dès que l'écoute compte, sans changer de page.
- **« Voir tout » des récemment joués et des titres aimés** montre tout ce
  qu'affiche l'accueil, y compris les morceaux hors bibliothèque (signalé
  par miguelmonfortenicolas).
- **Titres longs coupés proprement sous macOS** sur l'accueil (Ajoutés
  récemment, Genres, Reprendre) : ils débordaient sur la carte voisine
  (signalé par miguelmonfortenicolas).

### Sous le capot
- **Accès à la base réorganisé** : toutes les requêtes SQL passent par des
  repositories, et les 269 commandes de l'interface sont rangées par domaine
  dans leur propre fichier.

## [0.4.1] - 2026-10-27

Les podcasts se lisent plus vite sans voix déformée et se parcourent par
chapitres, les écoutes partent vers ListenBrainz, les playlists s'échangent
en .m3u avec les autres lecteurs, et les compilations d'un serveur ne sont
plus éclatées en dizaines d'albums. L'appli parle la langue du système dès
le premier lancement, chaque profil a son image, et les paramètres se
replient.

### Interface
- **Plus de menu du navigateur au clic droit** (Recharger, Inspecter…) là
  où l'appli n'a pas son propre menu ; copier et coller restent dans les
  champs de saisie.
- **Langue du système au premier lancement** (français, anglais, allemand,
  espagnol ou italien, sinon anglais), au lieu du français pour tous
  (suggestion de FabiRich). Une installation existante garde sa langue.
- **Image de profil** : une photo ou une image de son choix, recadrée en
  carré, à la place de l'initiale (suggestion de FabiRich).
- **Paramètres repliables** : un clic sur le titre d'un groupe le replie ou
  le déplie, et l'appli s'en souvient ; une recherche rouvre tout.

### Suivi d'écoute
- **ListenBrainz** (Réglages → Écoute en ligne) : chaque profil relie son
  compte par son jeton personnel ; les morceaux écoutés à moitié (ou 4 min)
  y sont envoyés, avec le morceau en cours si on le souhaite. Hors
  connexion, les écoutes attendent et partent plus tard. La déconnexion
  demande confirmation, en indiquant les écoutes encore en attente.

### Serveurs de musique
- **Compilations réunies** : sans tag « artiste de l'album », Navidrome ou
  Jellyfin éclatent une compilation en un album par artiste (« NRJ Hit Music
  Only » en 50 albums). RustMusic les réunit en un seul album « Various
  Artists », comme pour les dossiers locaux. Deux albums différents au même
  titre (« Greatest Hits ») restent séparés. J'aime, playlists et récents ne
  bougent pas.

### Playlists
- **Import et export .m3u / .m3u8** (foobar2000, VLC, Winamp…) : chaque liste
  devient une playlist, ses morceaux retrouvés même si elle a été écrite sur
  un autre ordinateur ; « Exporter en .m3u8 » dans le menu d'une playlist.

### Podcasts
- **Vitesse de lecture** de 0,5× à 3× depuis le lecteur (préréglages de
  0,75× à 2×), sans voix de
  « chipmunk » : la hauteur est gardée. Chaque émission retient sa vitesse ;
  une vitesse par défaut se règle dans Réglages → Écoute en ligne. Pendant
  un épisode, la sortie exclusive cède la place à la sortie partagée.
- **Chapitres** : quand l'émission en fournit (dans le flux ou dans le
  fichier MP3), ils apparaissent en repères sur la barre de progression, le
  chapitre en cours s'affiche sous le titre, et une liste permet d'y sauter
  (précédent / suivant, lien du chapitre s'il y en a un).
- **Vérification des nouveaux épisodes réglable** : jamais, toutes les
  heures, toutes les 6 heures ou une fois par jour.
- **Effacer l'historique d'écoute** (Réglages → Écoute en ligne) : tous les
  épisodes redeviennent non écoutés, sans position de reprise.
- **« Vider la liste »** (menu « … » de « À écouter ») : chaque émission
  revient avec son prochain épisode.
- **Menu « … » sur les cartes de « À écouter »** : retirer l'émission de la
  liste (elle revient au prochain épisode ou à la reprise d'un épisode),
  marquer l'épisode écouté, ouvrir l'émission.

### Radios
- **Effacer l'historique** : dernières radios écoutées et titres passés ;
  les favorites restent.

### Sous le capot
- **Compteurs d'albums par artiste** des bibliothèques de serveur
  recalculés à chaque synchronisation : certains étaient faux.
- **Ménage** : environ 1 000 lignes de code qui ne servaient plus retirées,
  un index de base de données en double supprimé, anciennes sauvegardes
  d'interface (fichiers « avant-refonte ») effacées.

## [0.4.0] - 2026-10-23

Votre musique hébergée chez vous, les podcasts et les radios arrivent dans
RustMusic. Serveurs : Navidrome (et tout serveur Subsonic), Jellyfin et les
serveurs DLNA des NAS deviennent des sources, chacune avec ses
bibliothèques, ses playlists, ses titres aimés et son historique ; la
lecture démarre tout de suite et les albums choisis restent disponibles
hors ligne. Podcasts : recherche dans l'annuaire Apple ou par adresse de
flux RSS, classement des émissions les plus écoutées par pays, écoute
pendant le téléchargement, reprise là où on s'était arrêté. Radios : des
milliers de stations en direct, une pause qui ne fait rien perdre (différé
jusqu'à 30 minutes) et le titre en cours. La barre latérale s'organise à la
main, et un mégaphone présente les nouveautés de chaque version.

### Serveurs de musique (bêta)
- **Ajouter un serveur** (Réglages → Stockage → Serveurs) : Navidrome et
  tout serveur compatible Subsonic (Gonic, Airsonic…), Jellyfin (mot de
  passe ou clé d'API), ou serveur DLNA du réseau (MiniDLNA, NAS…), trouvé
  tout seul ou par son adresse. Les dossiers choisis deviennent des
  bibliothèques ; d'autres s'ajoutent plus tard par « Dossiers… ». Le mot de
  passe n'est jamais enregistré : seulement une empreinte, un jeton de
  session ou la clé d'API.
- **Synchronisation** du catalogue (titres, albums, artistes, pochettes),
  comme un scan : seul ce qui a changé est réécrit.
- **Lecture immédiate** : le morceau joue pendant qu'il arrive, les sauts
  restent rapides, le suivant se prépare d'avance. Qualité par serveur :
  fichier d'origine (bit-perfect possible, DSD compris) ou MP3 320, 192 ou
  128 kbit/s transcodé par le serveur. Un cache de 2 Go garde les derniers
  morceaux écoutés.
- **Hors ligne** : « Garder hors ligne » sur un morceau, un album, un
  artiste, un genre ou une playlist du serveur ; ils restent jouables
  serveur éteint.
- **Retour au serveur** : J'aime, notes, écoutes et « en cours de lecture »
  lui sont renvoyés (Subsonic ; favoris, écoutes et en cours pour
  Jellyfin) ; serveur injoignable, ils partent plus tard.
- **Playlists du serveur** (Subsonic et Jellyfin) : importées, modifiables
  dans les deux sens, créées sur le serveur depuis RustMusic. Elles ne
  s'épinglent dans la barre latérale que si on le demande, serveur par
  serveur (Navidrome importe aussi les `.m3u` des albums).
- **Paroles du serveur** quand il en a, avant la recherche en ligne.
- **Serveur injoignable ou désactivé** : ses morceaux sont sautés à
  l'enchaînement ; un serveur DLNA qui a changé d'adresse est retrouvé tout
  seul sur le réseau.
- **Retirer un serveur** (en tapant SUPPRIMER) efface son catalogue, ses
  traces et son cache, arrête sa lecture en cours ; rien n'est touché sur le
  serveur.

### Sources
- **Bouton « Source »** en haut de la barre latérale : « Cet ordinateur »,
  chaque serveur, ou « Toutes les sources ». Chaque source a ses
  bibliothèques, ses playlists, ses titres aimés, son historique, sa
  recherche et son accueil ; changer de source ne coupe pas la lecture. Le
  bouton n'apparaît qu'avec un serveur : sans serveur, rien ne change.
- **Une playlist appartient à une source** et n'accepte que ses morceaux.
  Dans une source serveur, on choisit de la créer sur le serveur ou dans
  RustMusic seulement ; la page Playlists les range en deux groupes.
- **« Toutes les sources »** : un album ou un morceau présent en local et
  sur un serveur n'est qu'un résultat de recherche, avec un disque et un
  nuage pour lire ou ouvrir l'une ou l'autre version (la version préférée
  se règle).

### Recherche
- **Page de résultats refaite** : meilleur résultat, morceaux (qualité et
  durée), albums et artistes, filtres par type, « Tout lire ».
- La recherche ne fouille plus que les bibliothèques du profil actif.

### Podcasts
- **Nouvelle section « Écoute en ligne »** dans les réglages : les podcasts
  s'y activent (désactivés par défaut). On y choisit aussi le mode d'écoute
  et le pays de l'annuaire, et on y voit la place prise par les
  téléchargements et ce qui passe par le réseau.
- **Trouver une émission** : recherche dans Apple Podcasts, ou adresse d'un
  flux RSS collée telle quelle. « Les plus écoutés » suit le classement
  Apple du pays choisi (drapeaux dans le menu ; par défaut celui de
  l'ordinateur), par catégorie, triable par classement, nom ou dernier
  épisode.
- **Ouvrir une émission** : un clic sur une émission de l'annuaire ouvre sa
  page, avec ses épisodes et la lecture (l'abonnement se fait au passage).
  Le clic droit ou le menu « … » d'une carte propose un **aperçu** sans
  s'abonner (fiche et derniers épisodes, en deux colonnes), l'abonnement ou
  le désabonnement, et les favoris.
- **Accueil des podcasts** : « À écouter » (un épisode par émission, celui
  commencé ou le plus récent), « Mes podcasts » triable par dernier épisode,
  nom, date d'abonnement ou nouveaux épisodes.
- **Fiche d'une émission** : épisodes rangés par mois, plus récents ou plus
  anciens d'abord, filtre « Non écoutés », carte « Reprendre l'écoute »,
  tout marquer comme écouté, lien vers le site.
- **Écoute pendant le téléchargement** : la lecture démarre au bout de
  quelques secondes, et un saut loin devant ne fait pas attendre la fin du
  téléchargement. Au choix, l'écoute après téléchargement complet. Vers un
  lecteur réseau UPnP, l'épisode est d'abord téléchargé en entier.
- **Reprise et suite** : un épisode reprend là où on l'avait laissé, passe
  « écouté » à la fin, et les épisodes non écoutés qui suivent prennent la
  suite. « Lire ensuite » et « Ajouter à la file » placent un épisode dans
  la file d'attente. Les épisodes n'entrent pas dans « Récemment joués » et
  n'ont pas de bouton favori.
- **Téléchargements** : une page fait le bilan des épisodes gardés sur
  l'ordinateur (nombre, place prise, épisodes déjà écoutés et place
  récupérable, barre de l'espace par émission) ; on y supprime un épisode,
  une émission, les épisodes écoutés ou tout. Les fichiers portent un nom
  lisible (`Émission/2026-10-21 Titre.mp3`).
- **Favoris** : une étoile épingle une émission dans la barre latérale,
  sous « Podcasts », et en tête de « Mes podcasts ».
- Les nouveaux épisodes sont cherchés en arrière-plan ; « Tout vérifier »
  relit tous les flux à la demande.
- **File d'attente des épisodes**, à part de la musique : l'épisode suivant
  de la même émission prend la suite.
- **Téléchargement automatique**, émission par émission, des nouveaux
  épisodes ; les épisodes écoutés s'effacent après 24 h (réglable).
- **OPML** : importer ou exporter ses abonnements depuis une autre appli.

### Radios
- **Activables dans Réglages → Écoute en ligne** (désactivées par défaut),
  avec une entrée « Radios » dans la barre latérale, illustrée du logo de
  la dernière radio écoutée.
- **Trouver une station** dans l'annuaire libre Radio Browser : recherche
  par nom, « Les plus écoutées » du pays choisi, par genre (Info, Pop, Rock,
  Jazz, Classique…). On peut aussi coller l'adresse d'un flux (.mp3, .m3u,
  .pls) : la station est reconnue par l'annuaire quand il la connaît (nom,
  logo, genres). Une station listée plusieurs fois n'apparaît qu'une fois,
  dans sa meilleure version ; un flux AAC+, que le décodeur ne lit qu'en
  qualité réduite, est signalé.
- **Mes radios et Dernières écoutées** : l'étoile garde une station en
  favorite ; les 30 dernières radios lancées sont retenues. Le menu « … »
  (ou le clic droit) propose aussi le site de la radio et l'adresse du
  flux.
- **Écoute en direct** : le lecteur passe en mode radio, avec le logo, la
  station, le titre en cours quand la station l'annonce, et une bande « EN
  DIRECT » à la place de la barre de progression ; Précédent et Suivant
  passent d'une radio favorite à l'autre. Le mini-lecteur suit.
- **Pause en différé** : pendant une pause, la radio continue d'arriver
  (jusqu'à 30 minutes gardées) et la lecture reprend là où on l'avait
  laissée. « Revenir au direct » rattrape le retard. La pause compte d'où
  qu'elle vienne : bouton, clavier, touches média, minuterie de sommeil.
- **Coupure réseau** : la radio se reconnecte d'elle-même ; perdue pour de
  bon, un message le dit.
- **Une seule source à la fois** : lancer une radio arrête la musique, dont
  la file reste intacte ; relancer un morceau coupe la radio. L'ordinateur
  ne se met pas en veille pendant qu'une radio joue.
- **Qualité du flux** : quand une station en propose plusieurs, le menu
  « … » permet de choisir (AAC, MP3, débit). Les flux HLS (Radio France…)
  sont lus.
- **Titres passés** : l'historique des titres entendus sur une station, à
  vider quand on veut.
- **Sur un lecteur réseau** UPnP ou Sonos, la radio part comme un morceau.

### Nouveautés
- **Mégaphone dans la barre du haut**, à droite de la minuterie : les
  nouveautés de la version en quelques diapos, avec un bouton « Essayer »
  qui mène à chacune. Elles s'ouvrent d'elles-mêmes au lancement après une
  mise à jour, jusqu'à ce qu'on coche « Ne plus afficher au démarrage » ;
  une pastille signale celles qu'on n'a pas encore vues. La carte de
  soutien attend 30 s après leur fermeture.

### Barre du haut
- **Mégaphone et bouton de thème masquables**, comme le minuteur de veille
  (Réglages → Général → Intégration système).

### Barre latérale
- **Organiser la barre latérale** (menu « … » des Playlists) : les
  sections Playlists, Écoute en ligne et Épinglés se déplacent, comme les
  playlists épinglées, « Titres likés » et « Récemment joués », par leur
  poignée ou par les flèches. L'ordre est retenu.
- **Carte « Épinglez vos favoris »** : sa croix la ferme, et le choix est
  retenu. Elle masquait jusqu'ici les sections d'albums et d'artistes
  épinglés.

### Lecture
- **Historique par profil** : « Récemment joués » et les positions de
  reprise sont propres à chaque profil (ils étaient partagés).
- **Fin de la file** : la lecture s'arrêtait sur un morceau resté « en
  lecture ». Elle s'arrête maintenant et la barre de progression revient au
  début.
- Un seul morceau dans la file en répétition « Tout » est bien rejoué.

## [0.3.1] - 2026-10-18

La télécommande s'ouvre aux amplis Denon, Marantz et Yamaha, et retrouve un
ampli qui a changé d'adresse. Les réglages de sortie s'appliquent tout de
suite, sans relancer l'appli, et une sortie qui lâche en pleine lecture est
rouverte d'elle-même. L'ampli enchaîne enfin les morceaux servis par le
serveur DLNA.

### Réseau
- **Serveur DLNA : enchaînement des morceaux** d'un album ou d'un dossier.
  Interrogé sur un morceau, le serveur répondait par un dossier vide sans
  fichier : l'ampli s'arrêtait après le premier morceau et ne trouvait pas
  la pause. Il décrit maintenant le morceau (fichier, format, pause et saut
  permis), et un album ou un dossier annonce son vrai nombre de morceaux.

### Télécommande d'ampli
- **Denon, Marantz et Yamaha (MusicCast)** sont trouvés sur le réseau comme
  les Onkyo, Pioneer et Integra, avec les mêmes réglages : marche, volume au
  demi-décibel, entrées avec leurs noms personnalisés, modes, graves et
  aigus, zone 2. Sur l'entrée réseau, la liste et la lecture en cours
  s'affichent ; chez Yamaha, avec la pochette. Sous le nom de l'ampli, son
  modèle (« SR6015 »).
- **Ampli retrouvé après un changement d'adresse** sur le réseau (nouveau
  bail de la box) : la télécommande le cherche d'elle-même et garde sa
  nouvelle adresse. La recherche trouve aussi les amplis qui ne répondent
  pas aux annonces diffusées : elle interroge chaque adresse du réseau local.
- **Molette façon iPod** pour la navigation : un appui sur l'anneau pour une
  direction, un tour du doigt (ou la molette de la souris) pour défiler, OK
  au centre. Au choix, une ligne de touches plus compacte la remplace.
- Une longue liste de l'écran réseau défile dans sa case et suit le curseur,
  au lieu d'allonger le panneau.

### Bibliothèque
- **Sélection** : la même case à cocher partout. Dans les listes de
  morceaux (onglet Morceaux, fiches album, artiste, genre, période et
  playlist), elle apparaît même quand la colonne « # » est masquée : la
  colonne revient le temps de la sélection. Un seul bouton « Sélectionner »
  par fiche, celui de la barre du haut, et toujours en toutes lettres.
- **Import plus rapide**, surtout depuis un NAS : la pochette d'un dossier
  (cover.jpg…) est cherchée et lue une fois par dossier, et non plus pour
  chacun de ses morceaux, et chaque fichier n'est plus ouvert qu'une fois.
  Mesuré sur 10 000 FLAC en partage réseau : 15 fichiers par seconde au lieu
  de 1,6. Un rescan ne relit plus les fichiers inchangés.
- **Dossier introuvable au scan** (partage réseau non monté, disque
  débranché) : il n'est plus scanné comme vide, ce qui remettait ses totaux à
  zéro. Il est marqué « Inaccessible », un message le signale et ses morceaux
  sont conservés.
- **Partage réseau remonté sous un autre nom** (le NAS monté par son adresse,
  puis par son nom, ou l'inverse) : la bibliothèque ne trouvait plus rien.
  RustMusic retrouve le même partage et propose de mettre la bibliothèque à
  jour ; morceaux, playlists, favoris et file d'attente suivent.
- **Barre d'état lisible pendant un import** : un rescan affichait deux fois
  la même progression (« Rescan » et « Import en cours »), et les pastilles
  serrées faisaient chevaucher le chemin du fichier et la pastille DSP. Une
  seule pastille suit maintenant le rescan, avec le fichier en cours ; quand
  la place manque, le nom du fichier se tronque d'abord, puis le libellé,
  sans rien recouvrir.

### Lecture
- **Sortie audio perdue en pleine lecture** (câble USB capricieux, DAC
  réinitialisé, format changé dans Windows) : en mode partagé, le son se
  coupait jusqu'au morceau suivant alors que le compteur continuait. La sortie
  est maintenant rouverte d'elle-même et le morceau reprend là où il s'était
  coupé. Si elle ne revient pas en 5 s, la lecture passe sur la sortie du
  système, avec un message ; sans aucune sortie, elle s'arrête et le dit. Le
  morceau suivant retente la sortie choisie.
- **Réglages de sortie appliqués tout de suite** : changer de sortie, passer
  en exclusif ou en partagé, activer le DSD natif ou changer le profil de
  qualité relance le morceau en cours au même endroit, avec la nouvelle
  configuration. Jusque-là, rien ne changeait avant un morceau lancé à la
  main, et pas même au morceau suivant quand ils s'enchaînaient sans blanc :
  il fallait souvent relancer l'appli. En pause, le changement s'applique à
  la reprise.
- **Linux, mode exclusif** : le DAC, retiré à PipeWire le temps de la
  lecture, disparaissait de la liste des sorties, qui ne montrait plus que
  « Dummy Output ». Il y reste désormais, sélectionné.
- Quitter un lecteur réseau pour une sortie locale reprend directement sur
  la sortie choisie, et non sur la précédente.
- **Linux : son retrouvé sans cookie PulseAudio** (PipeWire seul, paquet
  Flatpak) : RustMusic ne joignait pas le serveur son et passait par la
  sortie ALSA « default », qui pouvait rester muette. Il se connecte
  maintenant au serveur son dans tous les cas.

### Soutien
- **Un merci après une mise à jour** : une petite carte, une fois par
  nouvelle version et jamais à la première installation, propose de soutenir
  le projet ; « Plus tard » ou « Ne plus afficher ».
- **Réglages → À propos → Soutenir RustMusic** : Patreon, Ko-fi, PayPal et
  une étoile sur GitHub.

### Divers
- **Licence corrigée dans À propos** : le texte affiché disait « Tous droits
  réservés » et interdisait la modification, à l'opposé de la licence réelle
  du projet. Il présente maintenant la GNU GPL v3 (utiliser, étudier,
  modifier, redistribuer sous la même licence), avec le lien vers le texte
  complet, dans les 5 langues.
- **Linux : description des paquets** : le .deb affichait « Description:
  (none) » ; les logithèques montrent maintenant une description de
  RustMusic.
- **Windows : RustMusic dans winget** (paquet `LaRevueGeeK.RustMusic`) :
  `winget install rustmusic` l'installe, `winget upgrade` le tient à jour.
- **Linux : paquet Flatpak** (`dev.rustmusic.RustMusic`), préparé pour
  Flathub. Les partages réseau ouverts dans le gestionnaire de fichiers sont
  lus en direct, la veille est retenue pendant la lecture par le portail du
  bureau, et la sortie exclusive et le DSD natif sont masqués quand le bac à
  sable n'a pas accès à la carte son. La pause automatique avant la mise en
  veille n'existe pas dans ce paquet. En rendu automatique, DMA-BUF est
  coupé et les pages sont dessinées par le processeur : avec le WebKitGTK
  du runtime, des éléments de l'interface clignotaient. Le GPU garde
  l'assemblage de la fenêtre, et l'interface sa netteté en haute densité.
  L'icône de la barre système s'affiche (trois points à sa place : l'image
  était écrite là où le bureau ne la voyait pas).
- **Logo net sur écran haute densité** : l'icône de la fenêtre et du dock
  était tirée de l'image de 32 px, floue à 200 %. Elle part maintenant de
  l'image de 512 px, que les paquets .deb et AppImage installent aussi.
- **Linux : démarrage sous Wayland sans XWayland** en rendu logiciel : X11
  n'est plus imposé quand il n'est pas disponible.

## [0.3.0] - 2026-10-14

RustMusic sort de l'ordinateur : la musique se lit sur les lecteurs, amplis
et appareils AirPlay de la maison. L'atelier de tags est refait pour être plus
simple, et va chercher ses valeurs sur MusicBrainz autant que sur Deezer.

### Réseau
- **Lire sur un lecteur réseau** (UPnP/DLNA, en bêta), à activer dans Réglages →
  Réseau (désactivé par défaut : sans lui, RustMusic ne cherche aucun appareil
  sur le réseau). WiiM, amplis et lecteurs réseau (Onkyo, Denon, Marantz,
  Yamaha…) apparaissent alors dans le menu de sortie du lecteur, section
  « Lecteurs réseau ». Une fois choisi, c'est l'appareil qui
  lit : le fichier lui est envoyé tel quel, sans conversion, donc en hi-res s'il
  le permet. La file, le seek, la pause, le volume et l'enchaînement sans blanc
  fonctionnent comme en local ; le titre, l'artiste, l'album et la pochette
  s'affichent sur l'appareil. Changer de sortie en cours d'écoute reprend le
  morceau au même endroit. Le lecteur choisi est retrouvé au lancement. Un
  format que l'appareil annonce ne pas lire (DSD, souvent) est signalé tout de
  suite.
- **Sonos** : les enceintes apparaissent sous le nom de leur pièce. Dans un
  groupe, la lecture est confiée d'elle-même à l'enceinte qui le pilote. Les
  Sonos lisent jusqu'à 24 bits / 48 kHz, et enchaînent avec un court blanc.
- **AirPlay** (AirPlay 1, en bêta) : les appareils AirPlay (amplis Onkyo,
  Denon, Marantz…, AirPort Express, Apple TV, Shairport Sync) apparaissent
  dans la même section, avec leur icône. Ici, c'est RustMusic qui lit et
  envoie le son à l'appareil, en qualité CD (16 bits / 44,1 kHz) : la file,
  l'enchaînement sans blanc, le Replay Gain, le seek et la pause restent ceux
  de RustMusic. La connexion reste ouverte d'un morceau à l'autre, la fin de
  l'un couvrant le démarrage du suivant. L'appareil joue environ 2 s après
  l'envoi : la position affichée suit ce qu'on entend, une pause s'entend
  aussitôt et la reprise repart de là où l'oreille s'est arrêtée. Le volume
  agit sur le son envoyé, jamais sur celui de l'ampli. Le titre, l'artiste,
  l'album, la pochette et la progression s'affichent sur l'appareil (selon ce
  qu'il sait montrer), au moment où le morceau s'entend. Un appareil protégé
  par mot de passe, ou qui n'accepte que l'AirPlay 2, n'est pas proposé ; le
  DSD n'est pas encore pris en charge.
- UPnP/DLNA et AirPlay s'activent chacun de leur côté, dans Réglages → Réseau
  (tous deux désactivés par défaut). Dans la barre du lecteur, une seule
  pastille « Réseau » montre par ses icônes ce qui est actif (lecteurs,
  AirPlay, partage DLNA), le détail au survol. Un clic ouvre un menu pour
  activer ou couper chacun d'un geste, avec son état (« Lecture sur
  TX-RZ900 », « En ligne · 192.168.1.24:8200 ») et un raccourci vers les
  réglages réseau.
- La recherche (UPnP et AirPlay en même temps) part de chaque carte réseau
  de l'ordinateur : un VPN ou une carte virtuelle ne cache plus les
  appareils du salon.
- **Serveur DLNA et VPN** : avec un VPN actif (WireGuard, OpenVPN…), le
  serveur s'annonçait avec l'adresse du tunnel, et les amplis du salon
  affichaient « Aucun serveur ». Il ne s'annonce plus que sur les cartes du
  réseau local, jamais dans le tunnel, répond à chaque appareil par la carte
  qui mène à lui, et l'adresse affichée est celle du réseau local.
- **Serveur DLNA : pause et déplacement dans le morceau** depuis l'ampli ou
  son appli. Le serveur ne disait pas qu'il les acceptait, et certains
  appareils (Onkyo notamment) refusaient la pause. C'est aussi le cas des
  morceaux envoyés à un lecteur réseau.
- macOS : RustMusic demande l'autorisation d'accéder au réseau local, sans
  laquelle macOS 15 bloque en silence la recherche et le serveur DLNA.

### Télécommande d'ampli
- **Piloter son ampli depuis RustMusic** (en bêta), à activer dans le nouveau
  menu Réglages → Télécommande (désactivé par défaut : aucun ampli n'est
  contacté sans lui). Les amplis Onkyo, Pioneer et Integra du réseau sont
  trouvés d'eux-mêmes ; une fois l'ampli choisi, une télécommande se range au
  bord droit de la fenêtre et sort par sa languette. En tête, un afficheur
  façon façade d'ampli montre la source, le mode d'écoute et le volume ;
  dessous, le volume (boutons, curseur, sourdine) et trois onglets :
  **Sources** (les vraies entrées de l'ampli, en tuiles), **Son** (modes
  d'écoute, graves et aigus, zone 2) et **Navigation**. Elle s'adapte à
  l'ampli : ses entrées, ses plages de volume et de tonalité, sa zone 2 s'il
  en a une. Ce qu'on change sur l'ampli lui-même (télécommande, façade)
  s'affiche aussitôt. L'ampli choisi est rejoint au lancement, et retrouvé de
  lui-même après une coupure.
- **Navigation** : sur l'entrée NET (ou USB), l'écran de l'ampli s'affiche
  comme dans son appli : services avec leur logo (Spotify, Deezer, TuneIn,
  DLNA, AirPlay…), dossiers et morceaux, curseur, puis la lecture en cours
  avec sa pochette, le temps et les touches lecture/pause, précédent,
  suivant, aléatoire, répétition. Une ligne s'ouvre d'un clic ; les flèches
  et OK pilotent la liste, ou le menu affiché sur la TV sur les autres
  entrées. L'onglet s'ouvre de lui-même au passage sur NET.
- **Mode mini** : la télécommande se réduit à l'afficheur, la mise en marche,
  la source et le volume ; un clic sur l'afficheur la rouvre en entier. Le
  choix est retenu.
- **Mise en veille par appui maintenu** sur le bouton marche (un peu moins
  d'une seconde, le bouton se remplit de rouge) : un clic égaré n'éteint plus
  l'ampli. L'allumage, lui, se fait d'un clic.

### Tags
- **Atelier refait** : un seul tableau, et un panneau d'édition à droite,
  qu'on replie d'un clic. En tête, l'album, le nombre de modifications en
  attente, **Annuler** (Ctrl+Z, avec le nombre d'étapes) et **Écrire N
  fichiers** (Ctrl+S). Les outils sont rangés dans deux menus, **Tags**
  (Compléter en ligne, Nettoyer, Numéroter, Pochette) et **Fichiers**
  (Renommer, Historique), chacun avec une ligne qui dit ce qu'il fait.
- **Points à vérifier** : titre, artiste ou album manquant, genre manquant,
  artiste de l'album vide, « feat. » dans l'artiste. Chaque point se corrige
  d'un bouton, ou filtre le tableau sur les morceaux concernés.
- **Édition dans le tableau** : double-clic ou F2, puis Entrée ou Tab pour
  passer à la cellule suivante. Sélection au clic, Maj et Ctrl. Chaque
  colonne a son menu : recopier la valeur sur la sélection, casse Titre,
  vider, masquer. Les colonnes affichées sont retenues ; l'artiste de
  l'album est masqué par défaut.
- **Panneau d'édition** : les champs du morceau, de l'album et des crédits
  (compositeur, commentaire). Une valeur saisie vaut pour tous les morceaux
  choisis ; un champ aux valeurs différentes le dit et les garde tant qu'on
  n'y écrit rien. Un champ modifié se rétablit d'un clic, et les genres déjà
  présents dans l'album sont proposés.
- **MusicBrainz** rejoint Deezer pour compléter les tags. Il donne aussi les
  compositeurs et la pochette en 1200 px (Cover Art Archive). Les éditions d'un même album se distinguent par l'année, le pays
  et le support (« 1991 · JP · CD »). La source choisie est retenue.
- **Compléter en ligne** refait, en deux étapes. D'abord l'édition : la
  recherche part d'elle-même, les éditions au même nombre de pistes que vos
  fichiers passent en tête, la plus probable est marquée « Meilleur choix ».
  Puis les champs : **Compléter les vides** (rien n'est écrasé), **Tout
  mettre à jour** ou **Personnalisé**, avec pour chaque champ la valeur de
  vos fichiers, celle de la source et l'effet (« Remplit 17 », « Remplace
  1 »), dépliable morceau par morceau. Un fichier mal associé s'écarte d'un
  clic. Tout arrive dans l'atelier, à relire avant d'écrire.
- **Albums à plusieurs disques** : les pistes portant le même numéro sur deux
  disques ne sont plus confondues, avec Deezer comme avec MusicBrainz, et le
  numéro de disque est proposé avec le reste.
- « Corriger les tags » devient « Éditer les tags » dans les menus.

## [0.2.10] - 2026-10-11

Un lecteur qui se fait tout petit, aux couleurs de son choix : volume dans le
mini-lecteur, micro-lecteur réduit à la pochette, couleur d'accent libre et
raccourcis clavier personnalisables. Les playlists passent au tableau de la
bibliothèque, les grandes collections s'ouvrent plus vite, les morceaux
démarrent sans attendre la carte son, et l'enchaînement sans blanc gagne en
précision. Sur une machine modeste ou virtuelle, l'interface s'allège et ne
clignote plus au défilement. La reprise au démarrage repart vraiment, la
fenêtre rouvre comme on l'a laissée, et sous Linux le mini et le micro-lecteur
se comportent enfin comme ailleurs.

### Lecture
- **Volume dans le mini-lecteur** : un bouton au bout des commandes ouvre la
  sourdine et la glissière ; la molette sur le bouton règle le volume. Bulle
  verticale ou horizontale, au choix dans Apparence → Mini-lecteur.
- **Micro-lecteur** : depuis le mini-lecteur, la fenêtre devient un carré de
  pochette. Au survol : précédent, lecture, suivant, la timeline du morceau,
  le volume (petite bulle) et le retour au mini-lecteur ; la molette règle
  aussi le volume. La poignée du coin agrandit la pochette jusqu'à trois
  fois, et la taille est retenue.
- Le mini et le micro-lecteur restent entiers dans l'écran : collés au bord,
  ils ne débordent plus en grandissant (retour au mini, panneau File ou
  Paroles).
- **Linux : le mini et le micro-lecteur prennent leur vraie taille** : la
  fenêtre gardait la taille du mode normal, GTK ignorant tout redimensionnement
  d'une fenêtre figée. La taille passe désormais par GTK directement, et la
  poignée du micro-lecteur fonctionne.
- **Linux : les commandes du micro-lecteur disparaissent** quand la souris
  quitte la fenêtre. WebKitGTK croyait la souris encore dessus ; la sortie est
  maintenant lue auprès de GTK.
- **Reprise au démarrage qui repart vraiment** : relancer le dernier morceau là
  où on l'avait laissé ne donnait souvent que du silence, le temps que le
  décodage rattrape la position (plusieurs secondes sur un fichier réseau ou
  rééchantillonné). Un saut au-delà de ce qui est décodé relance désormais le
  décodage à la position visée ; le début du morceau se décode ensuite. Un
  saut loin dans un morceau à peine lancé est lui aussi immédiat, et la barre
  de lecture se recale si le son tarde. Le bouton « Reprendre » de l'accueil
  suit le réglage « Reprendre là où je m'étais arrêté » (Réglages → Général) :
  coupé, le morceau repart du début.
- **Enchaînement sans blanc plus précis** : la piste suivante démarre dans le
  même bloc de son que la fin de la précédente, au lieu d'attendre un tour du
  lecteur. Avec un rééchantillonnage (fichier 44,1 kHz sur une sortie 48 kHz,
  par exemple), la fin du morceau n'est plus écourtée et le début n'a plus de
  court silence. Après un arrêt, le premier enchaînement de la lecture
  suivante est lui aussi sans blanc. Merci à l'auteur de la PR #3 pour
  l'analyse.
- **Linux : sortie exclusive retrouvée sur certains DAC USB** : quand PipeWire nomme la
  sortie d'après la base USB (« Fiio E10 ») et ALSA d'après la puce
  (« DigiHug USB Audio »), RustMusic ne retrouvait pas la carte et jouait en
  partagé (« Pas d'accès direct à cette sortie »). Il demande désormais à
  PipeWire quelle carte est derrière la sortie. Les capacités du DAC
  (fréquences, profondeur) s'affichent aussi dans la liste des sorties.

- **Démarrage instantané en mode partagé** : la sortie reste ouverte d'un
  morceau à l'autre, comme en mode exclusif. Certains DAC USB mettaient plus
  d'1,5 s à rouvrir leur flux à chaque changement de morceau ; seul le premier
  morceau paie désormais ce délai. La sortie se referme après 30 s sans lecture,
  ou dès qu'une lecture exclusive ou DSD a besoin du DAC.
- **Morceau qui décrochait en cours de lecture** : un tampon momentanément vide
  pendant le décodage (fichier sur un disque réseau, par exemple) pouvait être
  pris pour la fin du morceau et déclencher l'enchaînement trop tôt : le son
  sautait, puis le compteur reculait ou le morceau revenait. L'enchaînement
  attend maintenant que le morceau soit entièrement décodé, et l'affichage se
  recale sur le morceau réellement joué si les deux divergent.
- **Préampli Replay Gain pris en compte tout de suite** : changer le mode ou
  le préampli s'entend aussitôt sur le morceau en cours. Avant, le réglage
  n'agissait qu'à partir du deuxième morceau : le suivant, déjà préchargé pour
  l'enchaînement sans blanc, gardait l'ancien gain. Le gain d'une piste
  préchargée est désormais calculé au moment où elle démarre.

### Playlists
- **Le tableau de la bibliothèque partout** : une playlist, les Titres likés et
  Récemment joués s'affichent avec les mêmes colonnes, le même tri et le même
  menu que les morceaux de la bibliothèque. L'ancien tableau, dont les colonnes
  se décalaient, disparaît. « Retirer de la playlist » et « Retirer des likes »
  sont dans le menu de chaque morceau.
- **Sélectionner** : sur une playlist, et sur la page Playlists pour choisir
  plusieurs playlists d'un coup (lire, ajouter à la file…).

### Bibliothèque
- **Sélectionner sur les fiches** : les fiches artiste, genre et année ont leur
  bouton Sélectionner.
- Les anciens boutons « Sélectionner » et « Type d'affichage », restés sur la
  ligne des onglets (Mix, Années et les fiches), en sont retirés : ils
  doublaient ceux de la page et cachaient l'onglet Playlists.
- **Onglets Albums et Artistes plus rapides** sur les grandes collections : les
  pochettes ne se chargent plus toutes d'un coup, seulement à l'approche de
  l'écran (836 appels au lancement de l'onglet contre 21 sur une collection
  d'essai).
- **Pistes de compilations ignorées à l'import** : une compilation sans tag
  « artiste de l'album », du même titre qu'une autre rangée dans un autre
  dossier, perdait toutes ses pistes sauf la première (169 fichiers sur 2 424
  chez un utilisateur). Elles sont désormais indexées ; un nouveau scan suffit.

- **Gérer une bibliothèque depuis la barre latérale** : dans le sélecteur de
  bibliothèques, le bouton ⋯ de chaque ligne ouvre le même menu que « Gérer »
  (rescanner, dossiers, pochettes, import, suppression), sans avoir à l'ouvrir.
- **Renommer une bibliothèque** et **la définir par défaut**, dans ce menu comme
  dans « Gérer ».

### Apparence
- **La fenêtre rouvre comme on l'a laissée** : taille, fenêtre agrandie ou plein
  écran, et position (sauf sous Wayland, qui place lui-même les fenêtres). Elles
  sont enregistrées au fil des changements, et plus seulement à la sortie de
  l'appli, qui n'a souvent pas lieu avec l'icône de notification. Quitter en
  mini-lecteur ne les écrase plus. Le micro-lecteur retient aussi sa position
  (Windows, macOS).
- **Couleur d'accent au choix** (Apparence → Thème) : dix teintes prêtes ou
  une couleur libre. Le logo, les boutons, les sélections, les liens et
  l'écran de chargement la suivent ; le vert des états validés ne change pas.
- **Masquer les playlists de la barre latérale** (Apparence → Barre latérale) :
  playlists épinglées, Titres likés et Récemment joués disparaissent d'un clic,
  comme les albums et artistes épinglés.

- **Fenêtres au style de l'application** : toutes les popins (création et
  renommage de bibliothèque, playlists, éditeur de tags, renommage de fichiers,
  colonnes, recherche de pochette, import, réinitialisation, détails d'une
  sortie audio…) adoptent l'habillage des réglages : en-tête teinté, champs
  clairs, pied de fenêtre avec le bouton à la couleur d'accent. Elles suivent
  le thème clair ou sombre et la couleur d'accent choisie.
- **Effets visuels allégés** (Apparence → Options expert) : Auto, Complets ou
  Allégés. Allégés coupe les flous d'arrière-plan, le fondu des pochettes et le
  flou en direct des fonds, recalculés à chaque image au défilement. Auto les
  allège en rendu logiciel, sur un GPU virtuel, ancien ou absent, en machine
  virtuelle et sur une machine modeste (2 cœurs ou 4 Go de mémoire au plus) ;
  la raison s'affiche sous le réglage. Effet immédiat, sans relance.
- **Linux : plus de clignotement au défilement** sur les GPU mal gérés par
  DMA-BUF. Le réglage DMA-BUF « Auto » le coupe désormais selon le pilote
  graphique réel : GPU virtuel (VirtualBox, VMware, QEMU, Hyper-V), Radeon
  ancienne ou aucun GPU accéléré, en plus du pilote NVIDIA propriétaire. Une
  machine virtuelle avec un vrai GPU attribué le garde.

### Raccourcis
- **Raccourcis personnalisables** : dans Réglages → Raccourcis, un clic sur les
  touches puis la nouvelle combinaison. Une touche déjà prise est refusée en
  disant par quoi ; chaque raccourci se rétablit seul, ou tous d'un coup.
- **Basculer en mini-lecteur** : Ctrl + Maj + M (⌘ + ⇧ + M sur Mac).
- La sourdine (M) répond à la touche M sur un clavier AZERTY : c'était la
  touche « , ».

### Réglages
- Le bouton Retour des réglages ramène toujours à la page d'où l'on venait,
  même après plusieurs sections parcourues.
- **Relancer maintenant** : après un changement du mode de rendu ou de DMA-BUF
  (Linux), un bouton redémarre RustMusic pour l'appliquer. L'avertissement ne
  disparaît plus en quittant la page avant d'avoir relancé.

### Technique
- En développement, le journal détaille la lecture (enchaînements, fins de
  piste, seeks) et reçoit les incidents de lecture vus par l'interface.
- Dépendances JavaScript et Rust mises à jour (TypeScript reste en 6 : SvelteKit
  3 ne suit pas encore la 7).
- Tests du décodeur : après un saut lointain dès le démarrage, le tampon est
  identique, échantillon pour échantillon, à un décodage d'une traite.

## [0.2.9] - 2026-10-05

Correctifs remontés par les testeurs : un disque externe qui saturait la
mémoire, le DSD converti qui ne passait pas au morceau suivant, et un journal
qui restait vide quand il aurait dû aider.

### Lecture
- **Le DSD converti en PCM enchaîne enfin les morceaux** (macOS, DAC sans
  DSD natif). La fin du morceau n'était jamais signalée quand le décodage
  rendait un peu moins que la durée annoncée : la file restait bloquée.
- **Ouvrir un dossier** : les morceaux arrivent dans l'ordre de l'album et
  s'enchaînent.
- **Mode exclusif sur les haut-parleurs du Mac** : plus de silence avec la
  sortie système (erreur CoreAudio `!obj`). Le DSD natif profite du même
  correctif. Un DAC choisi dans la liste n'était pas concerné.

### Bibliothèque
- **Ajouter un disque externe ne fait plus exploser la mémoire.** Le scan ne
  tourne plus sans fin dans les raccourcis de dossiers qui bouclent (anciens
  disques système), saute la corbeille et « System Volume Information », ne
  garde que la pochette des morceaux qui embarquent tout un livret, et ne
  décode plus les images géantes.

### Fenêtre
- **Boutons de fenêtre façon macOS** dans l'ordre du système (rouge, jaune,
  vert), avec leurs symboles : fermer, réduire, plein écran. L'aperçu des
  réglages aussi.

### Sous le capot
- Le journal enregistre aussi les informations (sortie choisie, chaîne audio,
  conversions), et plus seulement les erreurs : celui d'un testeur restait
  vide.

## [0.2.8] - 2026-10-04

Le son tient enfin sa promesse de bit-perfect, la bibliothèque s'explore par
années, par mix et par playlists, l'application explique ses termes
techniques, et l'import se suit en direct et s'arrête à tout moment. Sous
Linux, l'affichage devient deux fois plus fluide et les sorties audio cessent
de se marcher dessus.

### Audio
- **Bit-perfect réel en mode exclusif**, sous Windows, Linux et macOS. La
  sortie baissait le son de 2 % même en exclusif, et la conversion vers le DAC
  n'était pas l'exacte réciproque du décodage. À volume 100 % et sans Replay
  Gain, chaque échantillon arrive désormais intact, vérifié par des tests sur
  des fichiers étalons 16 et 24 bits.
- La pastille « Bit-perfect » ne l'affirme plus à tort : il faut aussi les
  mêmes canaux, une source sans perte et un Replay Gain neutre. Une pastille
  « Exclusif » indique un DAC réservé dont le son est tout de même modifié.
- **Mode exclusif sous Windows : plus d'attente entre les morceaux.** Le DAC
  restait muet 2 à 4 secondes à chaque changement de morceau, le temps de le
  rouvrir. Il reste désormais ouvert tant que le format ne change pas : le
  morceau suivant démarre en 30 ms.
- **AIFF, ALAC et Opus sont lus.** Ils étaient annoncés sans être décodés. Les
  extensions en majuscules sont reconnues ; WMA et APE, jamais lus, sont
  retirés.
- **DSD natif (DoP) sans coupure sous Linux et macOS**, comme sous Windows.
  Sous Windows, le début du premier morceau DSD n'est plus coupé.
- Mode exclusif sous Linux et macOS : le morceau ne joue plus trop vite ou trop
  lentement quand le DAC refuse la fréquence du fichier.
- **Quand le mode exclusif ou le DSD natif n'aboutit pas, l'app dit pourquoi** :
  format refusé, DAC occupé, sortie sans accès direct, DoP refusé, fréquence
  convertie. Le motif apparaît dans le détail de la chaîne audio, sur la
  pastille du lecteur et dans Réglages → Audio.
- **Pas de mise en veille pendant la lecture** (réglage, activé par défaut).
  Sous Linux, la lecture se met en pause proprement quand l'ordinateur
  s'endort.
- Les commandes multimédia du système ne s'inversent plus (lecture qui
  devenait pause).
- **Un anneau tourne autour du bouton lecture** tant que le son n'a pas
  démarré : on ne croit plus à un plantage pendant l'ouverture du DAC.
- **Sous Linux, la sortie partagée passe par le serveur son** (PipeWire ou
  PulseAudio). Choisir son DAC ne bloque plus les autres applications, et les
  erreurs « format f32 non pris en charge » ou « périphérique occupé »
  disparaissent. La liste montre les vrais noms des sorties et les capacités
  réelles du DAC ; la sortie utilisée est cochée dès le lancement.
- **La sortie choisie est retenue d'un lancement à l'autre.** Elle ne l'était
  jamais : sous Linux, le DSD natif (DoP) retombait sans prévenir en
  conversion PCM après un redémarrage.
- **Mode exclusif et DSD natif sous Linux sans perdre la sortie par défaut.**
  La carte est libérée puis rendue proprement au système : le son des autres
  applications ne part plus vers l'écran HDMI après une lecture, et la carte
  ne disparaît plus jusqu'au redémarrage.
- Sous Linux, le DSD converti en PCM suit le réglage « Sortie exclusive »,
  comme les autres fichiers.
- Mode partagé sous Linux : la pause, le volume et les sauts réagissent tout
  de suite, au lieu de 2 secondes plus tard, et le morceau ne repart plus du
  début après une seconde de lecture.
- Passer au morceau suivant ne bascule plus vers une autre sortie, et le
  morceau précédent ne perturbe plus celui qui démarre.

### Comprendre le son
- **Bulles d'explication** : DAC, DSD, DoP, PCM, bit-perfect,
  rééchantillonnage… sont soulignés, un clic en donne la définition. Elles se
  désactivent dans Apparence.
- **Nouvelle page « Comprendre le son »** dans les réglages : le trajet du son
  en mode partagé et exclusif, ce que disent les pastilles du lecteur, et un
  glossaire.
- Les textes de Réglages → Audio disent plus clairement ce que fait chaque
  mode.

### Années
- **Onglet Années** : un déroulé par décennie, la plus récente d'abord, avec
  toute la décennie ou l'une de ses années, et le mix de l'époque.
- **Page d'une décennie ou d'une année** : ses albums, ses morceaux ou ses
  artistes.
- « Toutes les années » sur l'accueil.

### Mix
- **Page Mix** : les mix du jour, un mix par genre, par décennie, et les
  vôtres.
- **Créer un mix** : une recette (genres, notes, jamais écoutés, Hi-Res…) dont
  RustMusic tire chaque jour 30, 50 ou 100 titres. À la différence d'une
  playlist auto, qui contient tous les titres de ses règles.
- **Des mix variés** : un genre ne fait un mix que s'il réunit au moins
  5 artistes et 30 titres, et un artiste n'y place pas plus de 3 titres
  environ, mix créés compris. Fini les mix d'un seul artiste.
- « Pour vous » change de genres chaque jour, parmi les six plus fournis.
- Éditeur de mix et de playlist auto refait : aperçu de la vignette, recettes
  en cartes, nombre de titres trouvés en direct.
- Sur chaque mix : nouveau tirage, et « Garder en playlist » pour figer celui
  du jour.
- Sur l'accueil : « Tous les mix » et « Vos mix ».

### Playlists
- **Page Playlists** : toutes les playlists, avec recherche, filtre
  classiques / auto, tri, grille ou liste.
- **La barre latérale ne montre que les playlists épinglées**, comme les albums
  et artistes. Toutes le sont à la mise à jour, et une nouvelle l'est d'office.
  On épingle depuis la punaise d'une carte, le clic droit ou la page de la
  playlist ; le titre « Playlists » de la barre mène à la page.
- « Vos playlists » sur l'accueil.
- « Ajouter à une playlist » ne propose plus les playlists auto, qui ne
  recevaient rien.

### Import
- **L'import se suit en direct.** Le dossier ajouté apparaît tout de suite
  dans « Dossiers synchronisés », avec la recherche des fichiers (« 1 234
  trouvés »), puis l'avancement, la barre de progression et le fichier en
  cours. Sur un partage réseau, la longue recherche des fichiers ne laisse
  plus l'écran muet.
- **Un import ou un rescan s'arrête** depuis le popin des dossiers, l'écran de
  progression ou la barre d'état. Ce qui est déjà importé est gardé, et un
  message « Importation partielle » dit combien de titres, d'albums et
  d'artistes ont été ajoutés. Le bouton annuler de la barre d'état arrête
  vraiment l'import, au lieu de seulement masquer la tâche.
- Le compteur de titres de la barre latérale et de l'en-tête monte pendant
  l'import, et ne compte que les morceaux réellement nouveaux.
- Après un import, même arrêté, l'accueil, les Morceaux, les Genres et les
  Dossiers se rechargent : plus de « 0 résultat » alors que des titres ont été
  ajoutés.
- Un seul import à la fois : un second dit « Un import est déjà en cours » au
  lieu d'échouer sans rien dire.
- Une bibliothèque vide affiche la progression de l'import, d'où qu'il ait
  été lancé, avec les boutons Arrêter et Dossiers.
- **Un import n'empêche plus d'enregistrer la lecture** : position, historique
  et compteurs d'écoute échouaient pendant tout l'import, la base restant
  verrouillée.

### Premier lancement
- **Accueil de bienvenue** sans bibliothèque ou avec une bibliothèque vide :
  « Importer ma musique », les trois étapes, et un aperçu des sections. On
  peut aussi juste écouter un dossier sans rien importer.
- **Page d'import** : nom de la bibliothèque, import d'un dossier ou de
  fichiers, formats reconnus. Annuler le choix du dossier ne crée rien.
- Sans bibliothèque, toutes les tuiles de la barre latérale restent
  affichées et mènent à l'import, puis à la section choisie. Dans une
  bibliothèque vide, chaque onglet propose directement l'import.

### Navigation
- Onglets dans l'ordre Morceaux, Artistes, Albums, Genres, Années, Dossiers,
  Mix, Playlists. Années, Mix et Playlists se cochent dans Apparence.
- Mode « onglets en haut » : Accueil ouvre la barre du haut, et la barre
  latérale n'a plus de tuiles. « Les deux » est exactement la somme des deux.
- Les boutons Fichier et Dossier de la barre latérale sont affichés par
  défaut, et l'aperçu d'Apparence les place au-dessus des tuiles, comme dans
  la barre.
- Les vignettes de Titres likés, Récemment joués et des playlists sans
  pochette gardent leur couleur en mode sombre (le rose virait à l'olive) et
  leur icône se lit.

### Bibliothèque
- Les colonnes hors de l'écran à droite ne sont plus vides. Seule la liste
  défile horizontalement, avec sa barre en bas ; les en-têtes suivent.
- Cases de sélection dans Dossiers et dans toutes les listes de morceaux.
  Maj+clic ne surligne plus le texte.
- **Pochettes et portraits** : la récupération s'annule, ne se lance pas deux
  fois, ne retélécharge plus tout, et une panne réseau ne marque plus un
  artiste « introuvable ». Les images trop lourdes sont allégées, et
  « Nettoyer le cache des images » (Stockage) supprime celles qui ne servent
  plus. Les tags des fichiers ne sont jamais touchés.
- Fiche d'un morceau : pochette et portrait de l'artiste même quand le fichier
  n'en contient pas.
- **Fiche d'un genre refaite**, dans le style des autres fiches.
- Mode clair : sélecteur de profil, menus des playlists et des onglets, page
  Commentaires enfin lisibles.
- Panneau « Ensuite » : la vignette d'un morceau sans pochette intégrée
  reprend celle de l'album.
- Un nom de fichier long ne passe plus sous les pastilles du lecteur.
- Les liens « mailto » ouvrent la messagerie au lieu d'un message d'erreur.

### DLNA
- Les menus (Artistes, Albums, Dossiers) s'affichent dans la langue de l'app
  sur l'ampli, et plus toujours en français.

### Fenêtre
- **Plus d'écran blanc au lancement** : la fenêtre s'ouvre aussitôt sur un
  écran de chargement aux couleurs du thème, qui s'efface en fondu quand
  l'application est prête.
- Une bibliothèque s'affiche dès qu'on y entre, sans page vide le temps de la
  relire en base. La page Mix montre ses cartes en attente au lieu de sections
  qui apparaissent l'une après l'autre.
- **macOS : le bouton vert passe en plein écran**, comme dans les autres
  applications ; ⌥ + clic garde l'agrandissement. Le mini-lecteur sait en
  sortir et y revenir.

### Affichage sous Linux
- **Fin de la fenêtre grise au démarrage** : un cache de polices laissé par
  une autre application (Flatpak) bloquait l'affichage. Il est nettoyé au
  lancement.
- **Défilement deux fois plus fluide**, surtout en 4K : 37 images par seconde
  au lieu de 17 (transfert d'image DMA-BUF, sauf avec le pilote NVIDIA
  propriétaire).
- **Fonds flous bien plus légers** (reprise de la lecture, récents, paroles) :
  floutés une fois pour toutes au lieu de l'être à chaque image. Pendant la
  lecture, l'interface n'occupe plus un cœur entier du processeur.
- **Réglages → Apparence → Options expert** : mode de rendu, transfert
  DMA-BUF et fonds flous (pré-calculés ou en direct), pour les machines qui
  en ont besoin.

### Divers
- L'export des réglages conserve les playlists auto, les mix et l'épinglage.
- Le nettoyage du cache d'images épargne les pochettes de playlists.
- L'accueil, les statistiques et la page d'import ne sont plus coupés en bas
  sur une petite fenêtre.

### Sous le capot
- Passage à SvelteKit 3, Tauri 2.12, sqlx 0.9 et rubato 5 ; plus aucune
  faille signalée par `npm audit`. Les requêtes SQL construites à la volée ont
  été relues une à une.
- Les réglages de la base (journal, cache) valent pour toutes ses connexions,
  et plus seulement pour la première.
- Les imports internes passent de `$lib` à `#lib`, comme le veut SvelteKit 3 :
  fin des avertissements au lancement.

## [0.2.7] - 2026-10-01

L'application change de visage d'un bout à l'autre : accueil, barre latérale,
lecteur, bibliothèque, fiches et réglages. Tout est traduit dans les cinq
langues, et une grande bibliothèque ne la fait plus peiner.

### Accueil
- **Reprendre là où l'on s'était arrêté.** Le haut de l'accueil montre le
  morceau en cours ou le dernier écouté, sur sa pochette floutée, avec
  « Reprendre » à la position enregistrée et un panneau « Ensuite » : la suite
  de la file, sinon les derniers écoutés. Cette position n'était en fait
  jamais enregistrée : elle valait toujours zéro.
- **Mix « Pour vous »** : deux genres du jour, « Oubliés » (pas écoutés depuis
  plus de six mois) et « Haute résolution », chacun en mosaïque des albums
  réellement tirés. Un mix du jour reste le même toute la journée ; « Nouveaux
  mix » en tire d'autres.
- **« Au fil des décennies »** : une tuile par décennie présente dans la
  bibliothèque, qui lance un mix de l'époque.
- « Explorer par genre » en tuiles à icônes thématiques, « Récemment
  ajoutés », et « Récemment joués » : le dernier morceau en vedette, puis les
  albums écoutés avant — un clic reprend l'album au dernier morceau joué.

### Barre latérale et barre de titre
- **Barre latérale refaite** : sections en tuiles, sélecteur de bibliothèque,
  playlists avec la mosaïque de leurs pochettes, état du scan en direct
  (« Scan… 12 % ») et profil en pied de colonne. Elle se replie en icônes, et
  son pied se réduit à une ligne.
- **Albums et artistes épinglés** : depuis le menu d'un album ou d'un
  artiste, ils restent à portée de clic dans la barre latérale.
- Une seule barre de 60 px en haut : logo, navigation, recherche (Ctrl K),
  minuteur, thème, profil et boutons de fenêtre. L'ancien en-tête disparaît.
- La fenêtre « Dossiers synchronisés » est refaite, et ne reste plus coincée
  dans la largeur de la barre latérale.
- Le mode clair passe à des tons chauds, plus doux qu'un blanc pur.
- Désactiver les favoris masque aussi « Titres likés » dans la barre latérale.

### Lecteur
- **Un dock flottant teinté par la pochette.** Sa couleur suit l'album en
  cours ; une pochette en noir et blanc donne un lecteur neutre. La ligne
  d'état montre le format, la profondeur, la fréquence, le débit, le chemin du
  fichier et la chaîne audio en pastilles colorées : bit-perfect, DSD natif,
  traitement, sortie, DLNA. Le détail de la chaîne est redessiné étape par
  étape.
- Menu Sortie : noms de périphériques lisibles, badge de qualité par sortie
  (Qualité CD, Hi-Res, Ultra Hi-Res), interrupteurs du mode exclusif et du DSD
  natif (DoP).
- L'année de l'album est cliquable : elle ouvre les albums de cette année.
- **Mini-lecteur refait**, teinté lui aussi, avec la file et les paroles
  synchronisées en onglets. Revenir au lecteur complet ne laisse plus une
  fenêtre minuscule.

### Bibliothèque
- **Un en-tête commun à tous les onglets** : nom de la bibliothèque, chiffres
  (albums, artistes, titres, taille, dernier scan) et menu « Gérer » :
  rescanner, dossiers, pochettes, images d'artistes, import, suppression.
- **Albums** : recherche, filtres Hi-Res, Compilations, Sans pochette, Genre et
  Année, tri par titre sans l'article (« The Doors » à D), artiste, année ou
  date d'ajout, grille ou liste, badge de qualité sur la pochette.
- **Artistes** : même barre d'outils, filtre « Sans portrait », tri par nombre
  d'albums, de titres ou par durée d'écoute.
- **Morceaux** : densités Compacte et Détaillée, colonne Qualité (Hi-Res,
  Lossless, Lossy), filtres Hi-Res, Lossless, Favoris, Sans pochette et Genre,
  colonnes redimensionnables (double-clic sur Titre : largeur automatique).
  « Tout lire » joue la liste telle qu'affichée, filtres et tri compris.
- **Genres** : mosaïques de pochettes à la couleur du genre, trois artistes
  phares, part de la bibliothèque, filtres « Principaux » et « Sans genre »,
  tri par écoute récente, « Mix aléatoire ».
- **Dossiers** : cartes ou lignes, fil d'Ariane, état du scan de chaque
  dossier, « Lire le dossier ».
- **Navigation A–Z** sur Albums, Artistes, Genres et Morceaux quand le tri est
  alphabétique. Sur Morceaux, une lettre mène droit à sa place, même au milieu
  de neuf mille titres qui ne sont pas encore chargés.

### Fiches
- **Album** : badge de la meilleure qualité, lecture, aléatoire, favori de tout
  l'album, genres, date de sortie et label lus dans les tags, dossier, titres
  groupés par disque, autres albums de l'artiste, albums et artistes
  similaires. Précédent et suivant suivent l'ordre de la vue Albums.
- **Artiste** : portrait, période d'activité, discographie en carrousel, tous
  les titres groupés par album (repliables), « Apparaît sur », artistes
  similaires.
- **Morceau** : fiche complète — audio, tags, fichier, écoutes, note, « Lire
  ensuite », et les autres pistes du même album.
- Le haut de chaque fiche s'éclaire de la couleur de sa pochette.

### Réglages
- **Nouvelle présentation** : colonne de sections, recherche dans les
  réglages, compteur « n modifiés · Rétablir » sur chaque page.
- Apparence : aperçus vivants du thème, de la barre latérale et de la
  navigation ; style des boutons de fenêtre en cartes illustrées.
- Audio : liste des sorties avec leur type de connexion et leur palier réel,
  **« Tester le DAC »** sur la sortie choisie (et non plus sur celle par défaut
  de Windows), qualité de décodage et Replay Gain en sélecteurs illustrés.
- **Reprise de lecture** (activée par défaut) : la première lecture de la
  session repart de là où l'on s'était arrêté. Le réglage « Gapless » passe
  dans Général.
- Nouvelle section **Raccourcis** ; Réseau, Stockage et À propos refaits.

### Corrections
- **File d'attente sans pochettes ni titres depuis la vue Dossiers.** Sur un
  lecteur réseau, les chemins prenaient leur forme réseau (`\\?\UNC\…`), que
  la bibliothèque ne reconnaît pas. Ils gardent maintenant celle du dossier
  importé, et une file déjà enregistrée est réparée à l'ouverture. Les écoutes
  et les « j'aime » de ces morceaux comptent de nouveau.
- « Ajouter de la musique » puis Annuler figeait l'interface : la bibliothèque
  se chargeait derrière une boîte qu'on pouvait encore annuler.
- Le glisser-déposer de fichiers dans une bibliothèque fonctionne : les
  chemins des fichiers déposés n'arrivaient jamais.
- Un genre comme « 100% Hits » s'ouvre de nouveau.
- Le bouton agrandir / restaurer suit l'état réel de la fenêtre.
- Une réponse tardive n'affiche plus le contenu d'avant : paroles, dossiers,
  autocomplétion, pochettes, bibliothèque, lettres A–Z.
- L'accueil ne redemande plus un mix en boucle quand le tirage revient vide.
- « Léa » ou « The-Dream » gardent leur initiale dans le tri.
- Une colonne Titre élargie au-delà de 600 px n'est plus oubliée.
- Un rescan annonce son début, sa progression et sa fin.
- Maj+clic sélectionne de nouveau une plage après être sorti puis revenu en
  mode sélection.

### Traductions
- Environ 400 textes restés en français sont traduits en anglais, espagnol,
  allemand et italien : menus, notifications, formulaires, fenêtres, colonnes,
  playlists intelligentes. Les pluriels sont justes (« 1 titre »,
  « 2 titres »), et nombres, tailles, durées et dates suivent la langue.

### Performances
- Ouvrir une bibliothèque ne charge plus tous ses titres, seulement les albums
  et les artistes. Les statistiques des genres viennent de la base, pochettes
  comprises, en une requête au lieu d'une par genre.
- L'onglet Morceaux garde au plus 500 lignes en défilant, sans à-coup, et ne
  dessine que celles qui approchent de l'écran.
- Les listes ne se redessinent plus à chaque mise à jour de la position de
  lecture, soit une dizaine de fois par seconde.
- Fermée, la file d'attente ne dessine rien ; ouverte, elle montre ses titres
  par lots de 150.
- La recherche des Albums et des Artistes ne retrie plus à chaque frappe.
- Les miniatures de pochettes ne sont plus redemandées à chaque affichage.
- Seules les icônes réellement utilisées sont embarquées, au lieu de packs
  entiers : le code de l'interface passe de 12 à 2,5 Mo.

### Sous le capot
- Composants d'interface communs (boutons, menus, champs, carrousels,
  charpente des fiches) ; les grandes fenêtres d'édition de tags et de
  renommage sont découpées en morceaux lisibles.
- L'extension SQL inutilisée est retirée, et le code mort supprimé.
- Dépendances mises à jour pour trois failles signalées par `npm audit`
  (`devalue`, `nanoid`, `sharp`).

## [0.2.6] - 2026-09-27

Deux correctifs de lecture. Le lecteur ne se contredit plus, et un fichier
illisible ne le condamne plus au silence.

### Lecture
- **Un double-clic ne lance plus deux fois le même morceau.** En mode
  « simple clic = lecture », le navigateur envoie `click, click, dblclick` :
  trois demandes de lecture pour un seul geste. La première était déjà partie
  quand les suivantes arrivaient, et deux lectures se marchaient dessus — le
  son partait, mais l'état du lecteur restait celui de l'autre : bouton sur
  « lecture », barre figée à 00:00. Une demande identique qui suit de près
  est ignorée, et le double-clic ne relance plus ce que le clic a déjà lancé.
- **Le lecteur ne se croit plus à l'arrêt pendant qu'il joue.** Couper le son
  peut prendre plusieurs secondes selon le périphérique ; la lecture suivante
  démarrait entre-temps, et l'arrêt retardataire écrasait alors son état.
  Bouton sur « lecture », barre figée à 00:00, plus aucune progression — alors
  que la musique tournait. Un arrêt dépassé par une lecture plus récente
  renonce désormais à écrire.
- **Un fichier illisible ne bloque plus le lecteur.** Lorsque l'ouverture
  échouait — fichier corrompu, piste audio absente, périphérique qui refuse la
  négociation — deux drapeaux internes restaient levés : toute lecture suivante
  était refusée, et chaque arrêt attendait trois secondes dans le vide avant
  d'abandonner. Ils sont maintenant rabaissés en cas d'échec.

## [0.2.5] - 2026-09-25

Les albums et les artistes retrouvent leur identité : une compilation redevient
un album au lieu de cinquante-deux, un invité n'a plus « Various Artists » pour
nom, et un artiste présent sur une bande originale ne compte plus zéro album.
La lecture, elle, enchaîne enfin avec la suite de la liste.

### Albums
- **Une compilation ne forme plus un album par artiste.** L'identité d'un album
  incluait son artiste : sans tag « artiste de l'album », chaque piste fondait
  donc le sien. « NRJ Hit Music Only 2019 » comptait 52 fiches d'un titre
  chacune, « NRJ Music Awards 2012 » 44, « Taxi 4 » 22 — en tout 333 fiches en
  trop sur 1 236. Un album se reconnaît maintenant à son titre et à son
  dossier, les `CD1`, `Disc 2`, `Disque 3` étant rattachés au coffret auquel ils
  appartiennent. Les homonymes légitimes restent séparés : le « Best Of » d'AC/DC
  n'est pas celui de Suprême NTM.
- Le rassemblement se fait tout seul au premier démarrage. L'album fusionné
  appartient au tag « artiste de l'album » majoritaire — un featuring isolé ne
  transforme pas une pochette en compilation — et sinon à « Various Artists »,
  marqué comme compilation.

### Artistes
- **« Various Artists » ne remplace plus le vrai artiste d'un morceau.** Une
  seule variable servait à deux choses, l'artiste de la piste et le
  propriétaire de l'album, et la seconde écrasait la première. 309 morceaux
  portaient un nom qui n'était pas le leur : PJ Harvey, The White Stripes,
  Arctic Monkeys, Nick Cave… Les nouveaux fichiers sont justes d'emblée ; pour
  les anciens, Réglages → Stockage → « Réparer les liaisons d'artistes » les
  corrige, et annonce combien.
- **Un artiste n'affiche plus zéro album.** La page ne montrait que les albums
  qu'il possède ; un invité, un artiste de compilation ou de bande originale
  n'en possède aucun. 504 artistes sur 1 512 affichaient des titres et pas un
  album. Une section « Apparaît dans » réunit désormais les disques où ils ne
  font que figurer, sous leurs albums à eux.

### Lecture
- **La musique enchaîne avec la suivante.** Cliquer un morceau réduisait la
  file d'attente à ce seul morceau : rien à jouer ensuite, et l'option « en
  boucle » ne faisait que le rejouer. La liste d'où vient le clic devient la
  file — bibliothèque, album, artiste, playlists, recherche, dossiers, accueil.
  En aléatoire, le morceau cliqué ouvre le bal et le reste est tiré au sort.
- La file s'écrit en base en arrière-plan. Mettre une bibliothèque entière en
  attente représente près de 6 Mo : l'attendre repoussait le son à chaque clic.
- En mode « double-clic pour lire », un simple clic ne coupe plus le morceau
  en cours : il désigne, il ne commande pas le lecteur.

### Navigation
- **Le lecteur mène quelque part.** Son titre, son artiste et son album
  n'étaient que du texte : pour ouvrir la fiche de ce qu'on écoutait, il
  fallait le retrouver soi-même dans la bibliothèque. Les trois sont
  maintenant cliquables, sans rien changer à leur apparence — seul un
  soulignement apparaît au survol. Un fichier ouvert à la volée, absent de la
  bibliothèque, reste du texte simple.
- Dans « Récemment joués », l'artiste et l'album d'un morceau de la
  bibliothèque ouvrent leur fiche. Le titre continue de lancer la lecture.

### Menus
- Un bouton « … » sur les zones **Playlists**, **Bibliothèque** et **Ouvrir**.
  Il réunit ce qui n'avait sa place nulle part : réafficher les playlists
  masquées, déplacer les sections de la bibliothèque à gauche, en haut ou aux
  deux, choisir celles qui s'affichent, masquer la section « Ouvrir ».
- Clic droit sur une ligne de playlist : lire, modifier, supprimer.
- Option pour masquer « Ajouter aux favoris » partout où il apparaît, menu
  contextuel compris.

### Mémoire et processeur
- **La pochette ne traverse plus deux fois le pont vers l'interface.** Ses
  octets bruts voyageaient en clair dans chaque lecture de fichier, et une
  lecture part deux fois par clic. Sur une pochette ordinaire cela faisait plus
  d'un mégaoctet à sérialiser pour des octets utilisés une seule fois ; un test
  vérifie désormais que la charge utile reste sous 4 Ko.
- Le cache de données est borné à quarante fiches, les listes principales
  protégées, les plus anciennes évincées. Il grossissait sans limite.
- Survoler une grille ne déclenche plus une rafale de requêtes : le délai passe
  à 250 ms et le cache est consulté avant de repartir en base.
- Les lignes hors écran des grilles ne sont plus mises en page ni gardées en
  mémoire tant qu'on ne les atteint pas.

### Affichage
- Les playlists masquées n'apparaissent plus deux secondes au démarrage avant
  de disparaître : les réglages sont lus avant le premier rendu.

### Sécurité des données
- **Revenir à une version antérieure ne casse plus l'ajout de fichiers.** La
  nouvelle identité d'album supprimait la contrainte que l'ancien code vise
  pour ranger un morceau : réinstaller une 0.2.4 par-dessus laissait une
  bibliothèque lisible mais impossible à enrichir. L'ancienne contrainte est
  conservée à côté de la nouvelle.
- **Une sauvegarde est prise avant toute migration de la base**, par instantané
  cohérent plutôt que copie de fichier — le journal d'écriture en fait partie.
  Une seule copie est conservée, à côté de la base.

## [0.2.4] - 2026-09-19

Lancer un morceau d'un clic redevient fiable. Les artistes invités des tags
« X;Y » et « X Feat. Y » sont enfin crédités, et les compteurs d'artistes
disent la vérité. Les sections de la bibliothèque se placent et se choisissent.

### Lecture
- Le clic pour lancer un morceau ne rate plus. Un double-clic envoie
  `click, click, dblclick` : trois actions faites chacune d'une demi-douzaine
  d'appels asynchrones, sans garantie de finir dans l'ordre. Quand une
  sélection terminait après la lecture, son arrêt coupait le morceau qui venait
  de partir. Les actions passent maintenant par une file d'attente, et celles
  qu'une action plus récente rend caduques sont sautées.
- Le titre et la pochette déclenchaient deux actions par clic : leur propre
  gestionnaire, puis celui de la ligne. En mode sélection, la case était cochée
  puis décochée aussitôt ; en « simple clic = lecture », une sélection et une
  lecture partaient en concurrence.
- Liker un morceau ou ouvrir son menu ne le lance plus.
- Dans la liste détaillée, cliquer l'artiste ou l'album navigue au lieu de
  lancer la lecture.

### Tags multi-artistes
- Nouveau bouton « Réparer les liaisons d'artistes » dans Réglages → Stockage.
  Les bibliothèques indexées par une version antérieure ne créditaient que le
  premier artiste d'un tag ; un nouveau scan ne les rattrapait pas, puisqu'il
  saute les fichiers déjà indexés. La reprise ne relit aucun fichier — le tag
  est déjà en base — et peut être relancée sans créer de doublon.
- Sur la fiche d'un morceau, chaque artiste crédité a son propre lien. Le tag
  s'affichait d'une pièce derrière un lien unique, qui menait au premier nommé.
  Tant que les liaisons ne sont pas posées, l'ancien affichage est conservé.

### Artistes
- Le compteur de titres n'affiche plus « 0 ». Un artiste est rattaché à une
  piste de deux façons ; la liste n'en comptait qu'une, alors que la fiche de
  l'artiste interrogeait les deux.
- Les artistes qui n'ont plus ni piste ni album sont écartés de la liste, et
  l'en-tête les compte de la même façon. Retirer un dossier efface en cascade
  les pistes et les albums, mais pas la ligne d'artiste : le total ne
  redescendait jamais.
- Le classement des artistes les plus écoutés, dans les statistiques, n'est
  plus vide.
- « Artistes similaires » et « Albums du même genre » tirent dix entrées au
  hasard au lieu des dix premières par nom. Sur un genre qui compte deux cents
  artistes, les mêmes têtes de liste revenaient toujours.

### Sections de la bibliothèque
- Choix du placement : à gauche, en haut, ou les deux. En mode « en haut »
  elles suivent sur toutes les pages, y compris l'accueil.
- Choix des sections affichées, avec un plancher d'une section.
- Une section masquée reste visible tant qu'on s'y trouve : une barre qui
  n'indique pas où l'on est ment plus qu'elle n'encombre.
- Une entrée « Bibliothèque » apparaît dans la barre latérale quand elle ne
  liste plus aucune section, et mène à la dernière ouverte.
- « Explorateur » devient « Dossiers » partout : la même page portait deux noms
  selon l'endroit d'où on l'ouvrait.

### Affichage
- Les barres de défilement redeviennent visibles en mode clair. Depuis
  Chromium 121, `scrollbar-color` fait ignorer les règles `::-webkit-scrollbar`
  — et sa valeur n'avait jamais été déclinée pour le thème clair.
- Le bouton « choisir les colonnes » redevient cliquable. La même propriété
  bascule sur la barre du système, qui flotte par-dessus le contenu et
  s'élargit à l'approche du curseur : elle prenait le clic à sa place.
- Sur les pages album, artiste et genre, l'en-tête flouté et les sections du
  bas ne sortent plus de l'écran quand on fait défiler un tableau large.
- Masquer « Titres likés » et « Récemment joués », séparément pour la barre
  latérale et pour l'accueil.
- Masquer les boutons « Ouvrir un fichier » et « Ouvrir un dossier » de la
  barre latérale. Masqués par défaut : l'accueil propose déjà ces deux actions,
  nommées en entier.

### Performance
- Le compte d'artistes d'une bibliothèque passe de 8,5 secondes à 16
  millisecondes. Il demandait, pour chacun des artistes et pour chaque
  bibliothèque, jusqu'à trois recherches d'existence ; il rassemble maintenant
  en un seul passage les artistes qui ont du contenu.


## [0.2.3] - 2026-08-27

La vue tableau devient une vraie table : colonnes redimensionnables, en-tête
qui reste visible, et un mode d'affichage disponible partout. La sélection
multiple sort enfin de l'onglet Morceaux.

### Colonnes — Largeur
- Redimensionnement à la souris par une poignée sur le bord droit de chaque
  en-tête. Elle vit hors du bouton de tri : dedans, un appui pour élargir
  déclencherait le tri de la colonne.
- Double-clic sur la poignée : la colonne s'ajuste à son contenu. La mesure
  passe par un canevas et non par le DOM — les lignes portent
  `content-visibility`, donc celles hors du cadre n'ont pas de disposition
  calculée et les mesurer rendrait une largeur juste pour l'écran courant.
- L'intitulé entre dans le calcul : sans lui, une colonne ajustée à un contenu
  court afficherait « Dernière éc… » en en-tête.
- Les largeurs sont enregistrées par colonne, et « Rétablir les largeurs »
  ramène tout à l'origine.
- Le titre ne descend plus sous 180 pixels. Seule colonne compressible, il
  absorbait toute la compression et disparaissait au-delà d'une poignée de
  colonnes ajoutées.

### Colonnes — Affichage
- L'en-tête reste visible au défilement. Une valeur sans intitulé ne veut rien
  dire, surtout quand ce sont des tags qu'on a soi-même choisis.
- Numéro, pochette et titre entrent dans le sélecteur : les trois premières
  colonnes se masquent et se réordonnent comme les autres.
- Les réglages écrits avant ce changement sont repris, sans quoi les trois
  auraient disparu d'un coup.

### Modes d'affichage
- Vue tableau pour les onglets Genres et Dossiers, qui n'avaient que la grille.
- La bascule grille/liste s'affiche aussi sur les pages de détail — le mode y
  existait sans qu'on puisse le demander.
- Les sous-sections des pages de détail suivent le mode : autres albums de
  l'artiste, albums du même genre, artistes similaires, discographie.

### Sélection multiple
- Fonctionne sur les albums, artistes et genres, en grille comme en liste.
  Cocher un album développe ses pistes : le compteur annonce « 47 titres » et
  non « 3 éléments », et toutes les actions continuent de ne connaître qu'une
  seule sorte d'objet.
- Le bouton « Sélectionner » passe dans la barre d'onglets. Il n'existait que
  sur quatre pages ; l'onglet Dossiers et les pages de détail n'avaient aucun
  moyen d'entrer en sélection.
- Maj + clic étend depuis le dernier élément cliqué, comme dans un explorateur.
- « Tout » fonctionne partout : il s'appuyait sur une liste que seul l'onglet
  Morceaux remplissait.
- Un clic droit sur une ligne déjà cochée porte sur toute la sélection.

### Playlists
- Le nombre d'écoutes s'affiche sur chaque ligne, et seulement s'il y en a.
- Les playlists intelligentes se reconnaissent à une pastille dans la barre
  latérale, et leur compteur se recalcule au lieu de rester figé à sa valeur
  d'enregistrement.
- L'en-tête d'une playlist intelligente écrit ses règles en clair.
- Les recettes sont disponibles à la modification, sous « Remplacer par une
  recette » — elles étaient masquées, alors que repartir d'une recette est
  précisément ce qui répare une playlist mal réglée.

### Corrections
- « Simple clic = lecture » désactivé : cliquer une piste affichait
  « Préparation du morceau… » puis rien. Un clic produisait deux intentions
  concurrentes — la file mutée lançait la lecture, l'action la coupait
  aussitôt. Le même défaut appelait `playFile` deux fois quand le réglage
  était actif.
- Le titre était la seule colonne qu'on ne pouvait pas redimensionner :
  `flex` écrasait la largeur qu'on lui donnait.
- Une playlist intelligente refusait de s'afficher — toutes ses lignes
  portaient la même clé.
- Modifier une playlist intelligente réécrivait sa couleur et son icône : ni
  l'une ni l'autre n'était rechargée.
- Une recette appliquée après une autre gardait le nom de la première.
- Mode clair : cases à cocher blanches sur blanc, menu de sélection resté
  entièrement sombre, pastilles de tri quasi invisibles.
- Les pastilles de tri des pages album et artiste disparaissent en vue
  tableau, où l'en-tête trie déjà.
- Défilement absent sur les trois pages de playlist.
- Le menu contextuel ne propose plus « Retirer » sur une playlist
  intelligente : l'action n'aurait rien fait tout en semblant marcher.

## [0.2.2] - 2026-08-24

Les playlists se composent à partir de règles, les colonnes se choisissent, et
les réglages s'exportent.

### Playlists intelligentes
- Des règles sur 24 champs de la bibliothèque et sur n'importe quel tag des
  fichiers, avec groupes imbriqués, tri et coupe.
- Le nombre de morceaux retenus se recalcule pendant qu'on écrit les règles :
  « supérieur à » et « au moins » s'expliquent mal, un compteur qui passe de
  3 000 à 12 ne laisse aucun doute.
- Huit recettes toutes faites, dont « les styles les plus écoutés », qui somme
  les écoutes par genre au lieu de figer une liste décidée un jour.
- Le contenu ne se stocke pas, il se calcule : la page, la lecture, la mise en
  file et l'export passent tous par le même chemin sans connaître la
  différence.

### Compteur d'écoutes
- Il n'existait pas. La fonction était écrite dans le dépôt mais n'était
  appelée nulle part, et `play_count` valait zéro sur toute la bibliothèque.
- Une écoute compte au-delà de la moitié du morceau, plafonnée à une minute.
  Compter dès le premier échantillon aurait fait d'un survol de bibliothèque
  une série de fausses écoutes.

### Colonnes au choix
- 21 champs de la bibliothèque et tous les tags réellement présents dans les
  fichiers, recensés avec leur effectif — proposer la liste théorique noierait
  les cinq tags utiles sous trente-cinq inutiles.
- Tri par en-tête sur n'importe quelle colonne, dans les deux sens : en base
  pour l'onglet Morceaux, en mémoire ailleurs. Trier en mémoire une page sur
  quatorze mille morceaux donnerait un résultat faux à l'air juste.
- La vue tableau s'étend aux albums, artistes, genres et playlists.

### Export et import
- Réglages, profils, playlists et titres aimés dans un fichier JSON.
- Les playlists n'emportent pas d'identifiants, qui n'auraient aucun sens
  ailleurs : chaque piste part avec son chemin et de quoi la reconnaître si ce
  chemin a changé.
- L'import annonce ce qu'il fera avant de l'écrire, et ne remplace une
  playlist existante que si on le demande.

### Notation
- Demi-étoiles, en décimal. Les notes existantes valent déjà 1,0 à 5,0 :
  aucune donnée n'est transformée.
- Les notes lues dans les fichiers gagnent la même finesse, là où l'arrondi à
  l'étoile entière jetait la moitié de l'information.

### Corrections
- La file ne s'enchaînait pas en bit-perfect : le `Drop` des sorties
  exclusives levait le drapeau d'arrêt, et `playback-ended` n'était jamais
  émis. WASAPI et ALSA étaient touchés.
- Les compteurs de playlist mentaient. Retirer un dossier efface en cascade
  fichiers, pistes et entrées de playlist ; le compteur restait sur son
  ancienne valeur. Il se lit désormais au lieu d'être cru.
- Menus déroulants blancs en thème sombre : `color-scheme` n'était pas
  déclaré, et un fond translucide ne peut pas servir de surface à une liste
  déroulante.
- Listes plus fluides : `content-visibility` sur les lignes, et un flou
  d'arrière-plan par piste supprimé — son fond était uni, il n'y avait rien à
  flouter.
- Le téléchargement des portraits d'artistes est débrayable.
- La fenêtre retient sa taille et sa position.

## [0.2.1] - 2026-08-20

L'atelier de tags gagne de quoi ranger une bibliothèque, pas seulement la
corriger : trouver ce qui cloche, renommer, réorganiser les dossiers, et
revenir en arrière.

### Tags — Inventaire « à corriger »
- L'atelier ouvert sans sélection montre désormais ce qu'il y a à reprendre,
  au lieu d'un écran vide : sans titre, sans artiste, sans album, sans année,
  sans numéro, sans pochette, format non réinscriptible.
- Détection des incohérences d'album : années divergentes, compilation sans
  artiste d'album, numéros de piste en double, trou dans la numérotation.
- Détection des doublons : même titre et même artiste, à deux secondes près.
  Ils se chaînent de proche en proche — 180 / 181,5 / 183 secondes sont bien
  le même enregistrement, alors qu'aucune paire extrême ne tient dans la
  tolérance.
- Un clic sur une catégorie charge les fichiers concernés dans le tableur.

### Tags — Renommage des fichiers
- Motifs avec champs, complément par des zéros (`{track:02}`), repli
  (`{albumartist|artist}`) et groupes optionnels (`[{disc}-]`) qui
  disparaissent entièrement quand le champ est vide.
- Aperçu avant/après ligne par ligne, recalculé à la frappe, avec sélection
  individuelle : on décoche ce qu'on ne veut pas renommer.
- Détection avant exécution des collisions, des cibles déjà occupées, des
  renommages en chaîne et des chemins trop longs.
- Les noms sont assainis pour Windows, macOS et Linux. Les séparateurs
  `/ \ : |` deviennent un tiret — « Main Title / Chase The Red BMW » donne
  « Main Title - Chase The Red BMW » et non une suite de soulignés — et les
  ornements `? * " < >` disparaissent.
- Le motif s'applique aux tags **corrigés** : on corrige dans le tableur, on
  renomme d'après ce qu'on vient d'écrire.

### Tags — Réorganisation des dossiers
- Le motif recompose l'arborescence complète, avec quatre modèles courants.
- Les fichiers compagnons suivent : `.lrc` et `.cue` avec leur piste, les
  pochettes et les `.m3u` avec leur dossier — et seulement si tout le dossier
  part au même endroit.
- Nettoyage des dossiers devenus vides, jamais au-delà des racines de la
  bibliothèque.
- Le changement de volume est traité : copie, vérification, puis suppression
  de la source — jamais l'inverse.

### Tags — Journal et annulation
- Chaque lot est journalisé : renommages, déplacements, et l'état des tags
  avant réécriture.
- Écran d'historique avec le motif employé, les compteurs, et l'annulation
  en deux temps. Les cinquante derniers lots sont conservés.
- L'annulation rend compte comme un lot : elle peut échouer et le dit. Un
  fichier retouché depuis l'opération n'est pas remis en place.

### Tags — Règles de nettoyage
- Cinq règles, aucune cochée d'office : soulignés en espaces, retrait du
  numéro en tête de titre, uniformisation de « feat. », espaces en trop,
  capitales à l'anglaise.
- Aperçu cellule par cellule ; le résultat va dans les modifications en
  attente, pas dans les fichiers.

### Corrections
- **Un morceau renommé devenait illisible.** La file d'attente conservait
  l'ancien chemin : sept tables stockent un chemin absolu, et celle-là
  manquait à l'inventaire. Corrigé, et couvert par l'annulation.
- L'atelier et le cache de la bibliothèque se remettent à jour après un
  déplacement — ils gardaient les chemins d'avant.
- **L'application ne démarrait plus après une mise à jour partielle.** Quand
  la base a été migrée par une version plus récente, le démarrage échouait
  sans un mot : sous Windows une application graphique n'a pas de console, et
  les erreurs fatales ne passaient pas par le journal. Elle affiche désormais
  un message qui dit quoi faire.

### Interne
- Tout le SQL de données est passé dans `repository/` : trente et une requêtes
  vivaient encore dans les commandes et les services.
- 197 tests Rust.

## [0.2.0] - 2026-08-14

Deux chantiers structurants : la **sortie bit-perfect est complète sur les trois
systèmes**, et l'application sait désormais **écrire les tags** — pas seulement
les lire.

### Audio — Sortie bit-perfect sur les trois systèmes
- **DoP natif sous Linux** via ALSA `hw:` en accès exclusif : le DSD part au DAC
  sans conversion PCM, marqueurs DoP continus (musique et silence), sans
  resampling ni volume logiciel. Équivalent Linux du WASAPI exclusive de Windows.
- **Réservation D-Bus `org.freedesktop.ReserveDevice1`** : PipeWire/WirePlumber
  libère la carte avant l'ouverture exclusive et la reprend à l'arrêt. Plus
  aucune manipulation manuelle (`pactl`).
- **DoP natif sur macOS** via CoreAudio *hog mode*.
- **Sortie exclusive PCM** sur macOS et Linux, en plus du DSD.
- **Lecture sans blanc** entre les pistes.
- Persistance du périphérique de sortie : le choix est écrit en config et
  restauré au démarrage, l'énumération ne l'écrase plus.
- Énumération nettoyée : les alias ALSA virtuels (`plughw:`, `surround`,
  `iec958`, `sysdefault`…) sont filtrés aussi sur le champ pilote — fin des
  doublons dans la liste des sorties.
- Correction : deux endpoints portant le même nom brut ne se confondent plus.

### Audio — Replay Gain
- Lecture des tags `REPLAYGAIN_*` et application du gain sans base de données :
  atomique global greffé sur le volume, chaîne DoP intacte.
- Préampli réglable, modes piste / album, dans les Réglages Audio.

### Tags — Écriture complète (MP3, FLAC, DSF, DFF)
- Nouveau module `core/audio_metadata/injector/`, miroir en écriture de
  l'extracteur. Texte et images, sur les quatre formats.
- **Rien n'est perdu** : les frames et blocs non édités sont recopiés tels
  quels — corriger un titre ne fait perdre ni pochette, ni note, ni
  identifiants MusicBrainz. Une image conservée est recopiée octet pour octet,
  la promouvoir en pochette ne la réencode jamais.
- **Écriture en place** quand le bloc de remplissage le permet : 2613 ms → 20 ms
  sur un FLAC de 34 Mo via SMB. Repli sur réécriture atomique complète sinon.
- Les images sont désignées par un hash de leur **contenu**, jamais par leur
  position : un décalage d'indice supprimerait la mauvaise image.
- Le backend reçoit l'**état visé**, pas des opérations : ajouter, remplacer,
  supprimer, réordonner et définir la pochette tiennent en une seule écriture.
- Éditeur individuel : popin deux colonnes, suivi des modifications champ par
  champ avec rétablissement, veto de fermeture sur travail non enregistré,
  gestion complète des médias intégrés.

### Tags — Atelier par lot
- Nouvelle page dédiée, deux vues au choix : tableur ou liste + panneau.
- Moteur de traitement par lot avec progression, annulation entre les lots et
  rapport d'échecs ; une tâche qui panique devient un échec, jamais un arrêt.
- Édition multiple : un champ inchangé est **omis** et non envoyé vide — la
  distinction entre « ne touche pas » et « efface » est ce qui évite de
  détruire cent tags que personne n'a demandé de supprimer.
- Remplissage vers le bas, numérotation automatique, tri par colonne,
  pochette commune.
- Lecture parallèle des fichiers (rayon) : 769 ms → 35 ms à froid pour seize
  fichiers, et cent six allers-retours IPC supprimés.

### Tags — Récupération depuis Deezer
- Recherche d'album, appariement des pistes par titre, durée et numéro, avec
  score et niveau de confiance ; un appariement écarté n'est jamais appliqué.
- Écran de revue **par morceau** : les valeurs du fichier en regard de celles
  de Deezer, dépliables champ par champ. Trois niveaux de choix — une valeur,
  un morceau, un champ sur toute la sélection.
- Pochette par ligne : la vignette du fichier dans la liste, celle de Deezer
  en regard quand elle est retenue, avec ses dimensions et son poids **après
  préparation**. Cochée d'office seulement là où il n'y en a aucune.
- Recherche de **piste** pour un fichier isolé, avec comparaison avant/après et
  sélection champ par champ.
- Rien n'est écrit directement : tout passe par les modifications en attente de
  l'atelier, relues avant d'écrire.
- Débit limité côté client ; l'objet `error` des réponses est vérifié — l'API
  répond 200 même en cas d'échec.

### Réglages — Refonte en sous-pages
- Page monolithique éclatée en `/settings/general`, `appearance`, `audio`,
  `network`, `storage`, `about`, avec navigation latérale par sections et
  en-tête fixe.
- Nouveaux composants réutilisables : `OptionRow`, `ToggleSwitch`,
  `ActionButton`.

### Linux — Fiabilité du rendu
- Un démarrage GPU qui plante avant d'afficher l'interface (EGL_BAD_PARAMETER,
  fenêtre blanche) est détecté par fichier sentinelle et bascule
  automatiquement l'app en rendu logiciel au lancement suivant.
- Écoute du signal WebKit `web-process-terminated` : un crash du processus de
  rendu en mode GPU est persisté et l'app redémarre d'elle-même en logiciel.
  Jamais de boucle : un crash en mode logiciel n'est que journalisé.
- Un Alt+F4 sur la fenêtre blanche ne désarme plus la sentinelle.
- Détection SteamOS : rendu logiciel d'office sur Steam Deck.
- Variable `RUSTMUSIC_RENDER=gpu|software|auto`, prioritaire sur le réglage.
- `scripts/fix-appimage-wayland.sh` : retire les `libwayland-*` embarquées par
  linuxdeploy, cause racine du crash EGL sur SteamOS, Arch et Ubuntu 26.04.

### Accessibilité — Mode contraste élevé
- `<html data-contrast="high">` redéfinit les variables de couleur de Tailwind :
  tous les gris secondaires deviennent lisibles d'un coup, sans reprendre les
  composants un par un.
- Les flous d'arrière-plan sont coupés — ils brouillent le texte posé dessus.
- Focus clavier franchement visible ; `data-focus-ring` permet à un composant de
  **déplacer** l'indicateur, jamais de le supprimer.
- Cases à cocher entièrement redessinées : `accent-color` ne repeint que l'état
  coché, une case vide restait un carré blanc dessiné par le système. La coche
  est une image SVG de fond et non un pseudo-élément — WebKit ne rend pas ceux
  des champs de formulaire.

### Bibliothèque
- **Bibliothèque par défaut** : marqueur par profil, unicité tenue par un index
  partiel en base plutôt que par le code. Reprise automatique à la création de
  la première bibliothèque et à la suppression de celle par défaut.
- Menu contextuel au clic droit dans « Récemment joués ».
- « Corriger les tags » dans les menus contextuels des albums et des listings.

### Fiabilité sur les partages réseau
- `is_network_path()` ignorait les lecteurs mappés (`S:` pour `\\NAS\music`).
  Ces fichiers gardaient une poignée ouverte pendant la lecture, et SMB refuse
  alors tout remplacement — d'où l'échec « accès refusé » à l'édition. Le type
  de lecteur est maintenant demandé à l'OS, et la lecture depuis un NAS
  précharge enfin en RAM comme prévu.
- Windows refuse de renommer par-dessus un fichier en lecture seule :
  l'attribut est levé puis reposé. Réessai court pour les gêneurs passagers.
- Ouverture du dossier d'un morceau : `revealItemInDir` remplace `openPath`,
  dont la capability était limitée à `$HOME` et `$APPDATA`.

### Dépendances
- symphonia 0.5.5 → 0.6.0 (nouvelle API probe/décodeur/buffers, tags typés).
  Conversion audio via `copy_to_vec_interleaved`, qui couvre aussi
  S24/U16/U24/U32.
- Feature `isomp4` : les AAC en conteneur M4A sont désormais lisibles.
- rubato 2 → 3, Tauri 2.11.5, alsa 0.11, zbus 5, regex 1.13.
- SvelteKit 2.69.2, Vite 8.1.4, svelte-check 4.7.2. TypeScript maintenu en 6.x.
- sqlx maintenu en 0.8.6 (0.9 bloqué par tauri-plugin-sql).

### Projet
- Modèles d'issues GitHub et politique de sécurité.
- Bouton mini-lecteur déplacé dans la barre de titre, à côté des contrôles de
  fenêtre (adapté aux trois styles et aux deux positions).

### Connu, non livré
- Navigation clavier dans le tableur de l'atelier.
- Renommage de fichiers et restructuration de dossiers depuis des motifs de
  tags — prévus, non commencés.

## [0.1.9] - 2026-07-08

### UI — Minuterie de veille (sleep timer)
- Bouton minuterie dans l'en-tête (à côté du sélecteur de thème), avec menu déroulant premium
- Durées rapides (15 / 30 / 45 / 60 min) + durée personnalisée, ou mode « fin du morceau en cours »
- Compte à rebours affiché en direct ; met la lecture en pause à l'échéance
- Option pour masquer le bouton dans les Réglages (section Général)

### UI — Mini-lecteur (compact, toujours au premier plan)
- Bascule vers une fenêtre compacte always-on-top depuis le player (icône picture-in-picture)
- Infos de lecture (pochette, titre, artiste, badge qualité DSD/Hi-Res, fréquence), transport et barre de progression cliquable
- Deux onglets déroulants : File d'attente (cliquable pour sauter à une piste) et Paroles synchronisées (ligne active surlignée, défilement auto)
- Animation de déroulement fluide, fenêtre dimensionnée au pixel près sur son contenu
- Restauration de la fenêtre principale en un clic

### Corrections & maintenance
- Compatibilité avec la montée de version des dépendances (CPAL 0.18, rubato 2.0, reqwest 0.13, image 0.25, Svelte/Vite/TypeScript)
- Correction de compilation Linux (chemin de module `system_detect`)

## [0.1.8] - 2026-07-01

### Audio — WASAPI exclusive (Windows, bit-perfect)
- Backend WASAPI exclusive event-driven : bypass complet du mixeur Windows, format natif envoyé au DAC (vraie sortie bit-perfect)
- Pré-négociation du format sur le DAC ciblé AVANT le décodeur → le décodeur produit directement au rate natif (pas de resampling parasite ni de pitch faux)
- Ciblage du device par nom complet « Nom (Fabricant) » — corrige le cas où plusieurs endpoints partagent le même nom brut (le mauvais DAC était sélectionné)
- Le render WASAPI lit aussi le mode FullBuffer (comme CPAL) — corrige le silence total sur les profils qui basculent en pré-décodage
- Pré-remplissage du buffer avant `start_stream` — supprime le clic de démarrage
- Toggle WASAPI exclusive dans les Réglages ET dans le popup des sorties audio du player
- Badge permanent dans la status bar : « WASAPI » (bit-perfect) ou « Standard » (mixeur Windows), cliquable vers les Réglages

### Audio — DSD natif (DoP / DSD over PCM)
- Nouveau : envoie les fichiers DSD (.dsf/.dff) **tels quels** au DAC compatible DoP, qui les décode nativement — plus de conversion DSD→PCM
- Le DAC affiche « DSD » et reconstruit le flux 1-bit d'origine (bit-perfect). Porteur : DSD64→176.4 kHz, DSD128→352.8 kHz, DSD256→705.6 kHz
- **Moteur DoP persistant (gapless)** : le stream WASAPI reste vivant entre les pistes DSD compatibles (silence DSD dans les intervalles) → le DAC ne se re-verrouille qu'une fois, les pistes suivantes démarrent instantanément sans clic
- Warm-up au 1er morceau (le temps que le DAC verrouille le DSD) avec compteur figé → plus de début de morceau perdu
- Fermeture automatique du moteur (libère le DAC) au passage vers un format non-DSD, un DSD incompatible, ou après 5 s d'inactivité
- Fallback automatique et transparent vers DSD→PCM si le DAC refuse le format DoP
- Volume logiciel grisé en DoP (bit-perfect oblige — le volume se règle sur le DAC/ampli)
- Toggle « DSD natif (DoP) » dans les Réglages, badge « DSD natif » dans la status bar
- Encodeur DoP maison : inversion de bits DSF (LSB-first), marqueurs 0x05/0xFA posés par le backend en continu (anti-clic aux jonctions)

### Audio — Périphériques de sortie enrichis
- Nouvelle énumération détaillée : fréquences supportées, formats d'échantillon, canaux, marqueur défaut système, détection Hi-Res (≥24-bit et ≥88.2 kHz)
- Probing WASAPI par périphérique (Windows) : interroge directement le pilote pour connaître les capacités RÉELLES du DAC en exclusive (CPAL exposait la même table pour tous les endpoints)
- Modal de détails par périphérique : identité, formats, fréquences groupées par catégorie (CD / Hi-Res / Studio / Ultra Hi-Res), format Windows par défaut, taille de buffer
- Sélection de la sortie active depuis le player (badge Hi-Res, fréquence max) et depuis les Réglages
- Carte « Périphériques de sortie » dans Réglages > Audio

### UI — Refonte des Réglages
- Passage en mode pleine page avec sidebar de navigation à gauche (Général / Apparence / Audio / Réseau & DLNA / Stockage / À propos)
- Groupes « Préférences » et « Application », barre d'accent sur la section active, en-tête sticky avec titre + description par section
- Section « À propos » désormais intégrée directement (plus de sous-page séparée)
- Section Audio réorganisée : périphériques, WASAPI + DSD natif regroupés dans une carte hiérarchisée, qualité de décodage

### UI — Player & pipeline
- Popover pipeline enrichi : bannière bit-perfect / DSD natif, chaîne source → sortie, backend effectif, transport DoP
- Info « source → sortie » affichée en permanence dans la status bar (couleur selon le mode : bit-perfect / DSD natif / standard / resamplé / DSD→PCM)
- Modales portées vers le body (fix positionnement)

## [0.1.7] - 2026-05-21

### Audio — Profil de qualité de décodage
- Système de profils audio Auto / Qualité maximale / Équilibré / Compatibilité / Mode dégradé
- Auto détecte les VMs et le nombre de cœurs CPU pour choisir le bon preset (VM → Mode dégradé, < 4 cœurs → Équilibré, sinon Qualité maximale)
- Mode dégradé : filtre DSD 256 taps + sortie 44,1 kHz + pré-décodage complet du fichier en RAM avant lecture (zéro underrun garanti)
- Filtre DSD configurable par profil : 2048 / 1024 / 512 / 256 taps
- Resampler chunk size et sub-chunks adaptés au profil
- Settings : 5 cartes de sélection + bloc d'information affichant le profil résolu et la machine détectée

### Audio — Décodage parallèle DSD multicanal
- Parallélisation du DSD2PCM via rayon : 1 thread par canal pour les fichiers 3+ canaux (SACD multicanal 5.0 / 5.1)
- Stéréo et mono restent en séquentiel (overhead rayon non justifié)
- Speedup quasi-linéaire sur les multicanaux : un SACD DSD64 5.0 en Qualité maximale est désormais lisible sans grésillement sur un CPU normal

### Audio — Downmix multicanal vers stéréo (ITU-R BS.775)
- Remplace l'ancien "copie ch0 + ch1 seulement" qui supprimait la voix centrale et les surrounds
- 3.0 → stéréo : L + 0,707·C × 0,707
- 4.0 (quad) → stéréo : L + 0,707·LS × 0,707
- 5.0 → stéréo : (L + 0,707·C + 0,707·LS) × 0,5 (−6 dB pour éviter le clipping)
- 5.1 → stéréo : ajoute 0,5·LFE dans le mix
- Tu entends maintenant correctement les SACD multicanaux en stéréo

### Audio — Pré-chargement et seek
- Pré-chargement du fichier audio en RAM quand le morceau est sur un partage réseau (GVFS/SMB/NFS/SSHFS) ou en profil Bas / Mode dégradé — élimine les coupures liées à l'I/O
- Seek instantané en Mode dégradé pour DSD : drain du ring buffer dans un `Vec<f32>`, CPAL lit en mode FullBuffer (curseur indexé) au lieu du FIFO
- Fix race condition Phase 6 / CPAL sur le seek en Mode dégradé Symphonia (atomique dédié `pending_seek_frames`)

### Audio — Robustesse
- CPAL `BufferSize::Fixed` : la valeur est désormais clampée dans la plage supportée par le périphérique (fix stream silencieux sur certaines cartes Intel HD)
- Log des erreurs CPAL rate-limité (1ère, puis 1 sur 100 jusqu'à 1000, puis 1 sur 1000) — sur VM faible on peut en recevoir des centaines par seconde
- Defense-in-depth scanner DSD : `catch_unwind` supplémentaire à l'entrée DSD pour transformer toute panic des parsers DSF/DFF en erreur propre — impossible de tuer le batch d'import
- Aggregation des fichiers ignorés à l'import + event Tauri enrichi (`skipped: usize`)

### Système de notifications OS
- Notification native (Windows action center / macOS / Linux libnotify) au changement de morceau avec titre + artiste
- Skip de la première émission au démarrage (restore de queue ≠ action utilisateur)
- Toggle dans Réglages (icône cloche)

### System Media Transport Controls (SMTC / MPRIS / Now Playing)
- Le morceau en cours apparaît dans le mini-player Windows (volume flyout), l'écran de verrouillage, et le widget Now Playing macOS / MPRIS Linux (KDE Plasma, GNOME)
- Les touches média du clavier (play/pause/next/prev) fonctionnent désormais
- Serveur HTTP local dédié pour servir les covers (cross-OS, contourne la limitation Windows unpackaged qui rejette les `file://`)
- Toggle dans Réglages pour désactiver l'intégration (utile sur Linux sans D-Bus, Windows N sans Media Pack)
- Implémenté via le crate `souvlaki`

### Render mode (Linux)
- Override manuel Automatique / Accélération GPU / Rendu logiciel
- Auto détecte si l'app tourne en VM et bascule en software rendering pour la stabilité
- Settings dédiés avec bannière "Redémarrage requis"
- Variables d'environnement WebKitGTK / GDK appliquées avant le démarrage de Tauri

### UI Player
- Popover hover stylé sur le badge "source → sortie" (PipelineInfoPopover) — affiche Source / Décodage / Resampling / Sortie / Profil avec badges Bit-perfect / DSP / DSD→PCM
- Indication multicanal correcte dans le popover : "3.0" / "4.0" / "5.0" / "5.1" / "6.1" / "7.1"
- Layout responsive sur 3 breakpoints : mobile (stacked), intermédiaire 500-768px (cover + actions en haut, transport en bas), desktop ≥768px (3 colonnes)
- Toutes les actions transport (shuffle, ±10s, play, next, repeat) restent visibles à toutes les tailles
- Fallback titre depuis le nom de fichier pour les DSF/DFF sans tag DITI/ID3
- Indicateur de pré-décodage dans la StatusBar (Mo décodés / Mo total) au lieu d'un loader dans le Player

### Internationalisation
- Mise à parité totale des 4 langues : FR, EN, DE, ES (toutes à 282/282 clés strictement identiques)
- Sections rattrapées : bibliothèque (genres, artist_label, total_duration), réglages (audio_quality_*, render_mode_*, scan_on_startup, single_click_play, album_covers), pipeline, statistiques, recherche, common

### Stabilité & Bugs
- Détection automatique du format réel des images via les magic bytes : fix des covers PNG/WebP renommées en `.jpg` (warning `Format error decoding Jpeg: Illegal start bytes` éliminé)
- Iconify offline : pré-bundling de 7 collections (lucide, heroicons, mynaui, ph, radix-icons, tabler, uit) — fix des icônes invisibles sur Debian 12 + WebKitGTK 2.40, fonctionne désormais sans connexion
- Auto-config Linux : détection VM + variables d'environnement WebKit / GDK pour éviter les freezes au démarrage sur certaines VMs (KVM, KDE Wayland, AMD Mesa)
- Fix svelte-check : 10 erreurs préexistantes corrigées (EditPlaylistPopin, ProfilSelectorPopin, page détail morceau avec ajout de `library_artist_id` au modèle TS + SQL JOIN library_artists)

## [0.1.6] - 2026-05-05

### Audio metadata extractor — refonte complète
- Nouveau module `audio_metadata` (extractor + file_format + tag_format)
- Parser ID3v2.3 / v2.4 entièrement maison : 35+ frames mappés (TIT2, TPE1, TALB, TCON, TRCK, TPOS, TBPM, TKEY, POPM, APIC, USLT, COMM, etc.)
- Support des encodages ISO-8859-1 / UTF-16 BE+LE avec BOM / UTF-16BE no BOM (v2.4) / UTF-8
- Helpers unsynchronisation, synchsafe int, split_at_null encoding-aware
- Folder cover fallback consolidé (cover.jpg / folder.jpg / front.{jpg,jpeg,png,webp,avif})
- Champ `total_tracks` ajouté, `compilation` typé bool, parsing TCMP correct

### Lecture DSD native (DSF + DFF)
- Décodage en pur Rust, sans Symphonia ni FFmpeg
- Parser DSF (Sony) et DFF (Philips DSDIFF) avec leur format de bytes spécifique (LSB-first vs MSB-first)
- Convertisseur DSD → PCM via l'algorithme Gesemann avec LUT 256 × 256 + filtre Blackman-Harris 2048 taps (foobar2000-grade)
- Initialisation de l'historique du filtre à `0x69` pour éliminer le pop au démarrage
- Décimation fixe 32× (DSD64 → 88,2 kHz, DSD128 → 176,4 kHz, etc.)
- Pipeline complète : Decoder → DSD2PCM → Resampler rubato → ring buffer → CPAL
- Seek block-aligned validé sur DSF et DFF

### Frontend DSD
- Badge "DSD64" doré dans le player, les listes, les vues compactes
- Affichage du signal en MHz (au lieu de kHz) pour les DSD
- Helper `audioFormatTools.ts` : `isDsdFormat()`, `dsdLabel()` ("DSD64/128/256/512/1024")
- Le badge porte tout, le format/bits/kHz redondants sont masqués

### Serveur DLNA / UPnP intégré
- Découverte automatique sur le réseau local via SSDP multicast 239.255.255.250:1900
- Streaming HTTP avec support des Range requests pour le seek dans les apps clientes
- ContentDirectory : navigation par Artistes / Albums / Dossiers
- Multi-bibliothèques natif (chaque lib expose ses propres contenus)
- Covers DLNA via `<upnp:albumArtURI>` dans le DIDL-Lite
- Section "Réseau" dans les réglages : toggle, nom du serveur, port, statut, copier l'URL
- Indicateur de statut dans la barre du player
- Auto-start au lancement si activé en réglages

### Paroles synchronisées (Apple Music style)
- Table SQLite `lyrics` avec source enum (Sidecar, LRCLIB, Manual, None)
- Client LRCLIB pour récupérer automatiquement les paroles synchronisées
- Lecteur de sidecar `.lrc` à côté du fichier audio (heuristique has_synced_timestamps)
- Parser LRC frontend avec binary search activeIndex O(log n) + métadonnée offset
- Auto-scroll basé uniquement sur la ligne active (instant si delta > 3 lignes, smooth sinon)
- Fond cover floutée + voile noir + dégradé en arrière-plan du panel
- Service avec dedup in-flight pour éviter les requêtes en double

### Instance unique
- Plugin `tauri-plugin-single-instance` : un seul process à la fois
- Au second lancement, la fenêtre existante est restaurée, focus, demande d'attention sur la barre des tâches

### Stabilité & Qualité
- Fix critique : `LibraryFile.modified_at` (INTEGER en BDD vs `Option<String>` en entity) faisait échouer le décodage en `SELECT *` → aucun morceau n'apparaissait dans la vue Dossiers DLNA
- Logger termlogger + cleanup massif de la verbosité (info → debug pour les events per-action SSDP, HTTP, SOAP, audio player, DSD, resampler)
- Helper formatBitrate qui affiche en Mb/s quand bitrate ≥ 1000 kbps
- Composant réutilisable `NowPlayingCard` avec variantes default / blur (mutualisé entre QueuePanel et LyricsPanel)

## [0.1.5] - 2026-05-02

### Paroles synchronisées (foundation)
- Table SQLite `lyrics` + migration + repository + entité Rust
- Commandes Tauri `get_lyrics(path)` et `refresh_lyrics(path)`

### Section Apparence (réglages)
- Nouveau panneau "Apparence" avec sélecteur de thème Auto / Clair / Sombre
- Mini previews du thème dans chaque carte (split image)
- Application live à chaque changement, listener `prefers-color-scheme` pour le mode Auto

### Contrôles fenêtre — 4 styles + 2 positions
- Auto (détection OS) / macOS / Windows / Linux
- Style macOS : 3 traffic lights colorés
- Style Windows : 3 boutons rectangulaires
- Style Linux : 3 boutons ronds GNOME Adwaita
- Position à droite ou à gauche de la barre de titre

### Instance unique
- Plugin `tauri-plugin-single-instance` v2 (foundation, finalisé en 0.1.6)

## [0.1.4] - 2026-04-21

### Pochettes d'albums
- Recuperation automatique via l'API Deezer (menu contextuel album)
- Recherche manuelle via un popin premium avec grille de resultats
- Choix d'un fichier local comme pochette (file picker)
- Sous-menu "Changer de pochette" dans le menu contextuel album avec 3 options
- Batch "Pochettes d'albums" dans les settings pour traiter tous les albums sans pochette
- Filtre "Sans pochette" sur la page albums (toggle dans la FilterBar)

### Notation des morceaux
- Extraction automatique du tag POPM/Rating au scan (support des formats 0-5, 0-100, 0-255)
- Composant StarRating cliquable (5 etoiles vertes, hover preview, glow)
- Integration dans la vue liste compacte, la vue grille et la page detail du morceau
- Tri par notation dans la page morceaux (NULLs places en fin de liste)
- Sauvegarde en base avec update optimiste (UI reactive sans refresh)

### Navigation alphabetique
- Composant AlphabetNav reutilisable (A-Z + #) style ascenseur
- Scroll-to au clic sur une lettre (style Spotify/Apple Music)
- Lettres grisees pour celles sans entree
- Integre sur les pages albums, artistes et morceaux
- Bouton toggle dans la barre de vue pour afficher/masquer

### Filtres et tri
- Refonte premium de la FilterBar : select dropdown pour le tri + bouton direction ASC/DESC integre
- Filtre "Sans pochette" etendu aux morceaux
- Direction DESC par defaut pour notation, duree, date (plus intuitif)
- Memorisation du tri dans localStorage par contexte (morceaux / albums / artistes / genres)
- Layout uniformise avec hauteurs coherentes et dropdown flottant au clic

### Menu contextuel
- Sous-menu "Ajouter a une playlist" sur les menus contextuels (ajout groupe depuis les albums et selections multiples)
- Padding ajuste sur les sous-menus pour une hierarchie visuelle plus claire

### Settings
- Option "Simple clic = lecture" (single_click_play) sur les listes de morceaux

### Stabilite
- Double protection contre les crashs de scan : catch_unwind par fichier + par batch rayon complet
- Si un batch crash en parallele, fallback sequentiel automatique fichier par fichier
- Log des fichiers du batch problematique pour identifier le coupable

### Corrections
- Le tri etait reinitialise a chaque changement de bibliotheque sur la page morceaux

## [0.1.3] - 2026-04-07

### Selection multiple
- Mode selection sur les listes de morceaux (checkbox, barre d'actions flottante)
- Actions groupees : lire, ajouter a la file, ajouter a une playlist
- Boutons "Selectionner" / "Tout selectionner" dans la barre de filtres
- Support sur les 3 vues : cards, compacte et discographie

### Albums
- Bouton play au survol des covers dans la grille d'albums
- Bouton "..." (menu contextuel) au survol des covers
- Ajout de "Ajouter a une playlist" dans le menu contextuel album (ajout groupé de tous les tracks)
- Bouton "..." avec menu contextuel sur la page detail album
- Tri des morceaux par N° / Titre / Duree sur la page album
- Tri des "Autres albums" par Annee / Titre sur la page album
- Zoom lightbox sur la cover album (clic pour agrandir)
- Border-radius des covers reduit (rounded-lg)

### Artistes
- Tri de la discographie par Album / Annee / Titre
- Tri des albums par Annee / Titre
- Nom d'album + annee affiches dans la discographie
- Zoom lightbox sur la photo artiste
- Comptage correct des tracks pour les artistes featured (via library_track_artists)

### Queue
- Drag & drop fonctionnel via pointer events (reorganisation des morceaux)
- Effets visuels premium : ligne de drop emerald avec glow, opacite, scale
- Bouton play/pause dans le header de la queue
- Correction du style scrollbar

### Player
- Correction du bouton pause/play qui remettait le morceau a zero (resume au lieu de replay)

### Grilles responsives
- Ajout de breakpoints pour grands ecrans : 6 colonnes a 1536px+, 7 a 1800px+, 8 a 2200px+

### Stabilite
- Protection catch_unwind contre les crashs Symphonia sur fichiers corrompus/exotiques
- Ajout des extensions wav, aiff, opus, aac au scan de bibliotheque
- Changement de library redirige vers la meme section avec le nouveau library_id

### Configuration
- Categorie macOS corrigee : Music au lieu de DeveloperTool
- Support minimum macOS 10.15 (Catalina) pour Intel
- Licence "Free for personal use" dans la page A propos

## [0.1.2] - 2026-04-05

### Profils
- Ajout d'un bouton "Modifier" visible sous chaque profil dans la popin de selection
- Confirmation de suppression de profil : il faut taper "supprimer" pour confirmer
- La creation d'un profil ne quitte plus la popin et ne le selectionne plus automatiquement

### Page artiste — Performance
- Chargement progressif avec skeletons : le hero s'affiche instantanement, les sections se remplissent au fur et a mesure
- Nouvelles commandes backend ciblees : `get_albums_by_artist`, `get_similar_artists` (remplacent le chargement de TOUS les albums/artistes)
- Optimisation des requetes SQL : suppression des sous-requetes `OR IN (SELECT ...)` couteuses
- Ajout de 6 index SQLite manquants (`library_tracks.artist_id`, `library_albums.artist_id`, `library_albums.genre`, etc.)

### Playlists
- Ajout du bouton "Tout lire" sur la page playlist

### Recherche
- Correction du lien artiste dans les resultats de recherche (le `library_id` etait null)

### Feedback
- Remplacement du formulaire de contact (non fonctionnel) par une page avec lien mailto `contact@rustmusic.dev`
- Suppression des mentions a RiffFlow
- Mise a jour des traductions (FR, EN, ES, DE)

## [0.1.1] - 2026-03-30

### Linux
- Correction de l'affichage des covers sur Linux (contournement du bug WebKitGTK 2.50 avec le protocole `asset://`)
- Correction de l'encodage `%2F` dans les URLs asset sur Linux
- Ajout du support de compilation `.deb` et `.rpm`
- Correction du warning GTK `gtk_widget_get_scale_factor`

### Covers & Thumbnails
- Nouveau composant `CoverImg` avec chargement async et cache LRU (max 300 entrées, ~40MB)
- Commande Rust `read_cover_as_base64` pour servir les covers via IPC (fallback base64)
- Fonction `assetSrc()` pour corriger l'encodage des chemins Linux
- Support des tailles de miniatures (`full`, `1x`, `2x`) avec generation en background
- Reorganisation des covers : `covers/albums/` et `covers/artists/` avec sous-dossiers `full/1x/2x`
- Migration automatique des anciennes covers vers la nouvelle structure
- Redimensionnement rapide via `fast_image_resize` (SIMD) au lieu du crate `image`
- Generation a la volee des miniatures manquantes (`resolve_thumbnail`) avec fallback sur `full`
- Pool de threads dedie (50% des cores) pour la generation de miniatures en arriere-plan
- Double mode d'affichage : `asset` protocol (direct, rapide) ou `base64` IPC (fallback)
- Filtrage des images artistes par defaut de Deezer (detection du pattern URL sans hash)

### Images artistes
- Live update des images artistes : apparition en temps reel pendant le fetch Deezer
- Store reactif `artistImageReadyStore` avec event `artist-image-ready`
- Recuperation des images artistes en mode force (re-telecharge meme si le chemin existe en base)
- Sauvegarde des images artistes dans `covers/artists/full/` avec miniatures en background

### Import & Progression
- Nouveau composant d'import premium : cercle de progression avec glow, shimmer, ETA
- Estimation du temps restant en live pendant l'import
- StatusBar redesignee : gradient, shimmer, pourcentage, bouton d'annulation au hover
- Refresh automatique des donnees apres import (`libraryContentStore.refresh()`)
- Correction du freeze de 30s a l'annulation du dialogue d'import
- Loader d'import ajoute aux pages Genres et Explorateur de fichiers
- Migration des covers avec progression dans la statusbar

### Parametres
- Ajout du bouton "Ouvrir le dossier de donnees" (ouvre l'explorateur sur le dossier AppData)
- Notifications desactivees par defaut (option retiree des parametres, sera reintroduite plus tard)
- Traductions ajoutees (FR, EN, ES, DE) pour les nouvelles entrees

### UI
- Correction de la troncature des titres longs (noms de fichiers) dans toutes les vues (album, playlists, queue, player, stats, recherche)
- Ajout du `title` (tooltip au hover) pour afficher le nom complet des titres tronques

### Optimisation
- Tailles de covers adaptees par contexte : `1x` pour les listes, `2x` pour les grilles, `full` pour les pages detail
- Transaction SQL pour les migrations de covers (rollback en cas d'erreur)
- Generation des miniatures en 2 passes : deplacement + DB (rapide) puis resize en parallele (rayon)

## [0.1.0] - Initial Release

- Lecteur audio FLAC/WAV/MP3/OGG/OPUS
- Gestion de bibliotheques avec scan automatique
- Interface Svelte 5 + Tailwind CSS 4
- Mode clair / sombre
- File d'attente avec persistance SQLite
- Recherche globale
- Playlists et favoris
- Profils utilisateur
- Auto-update via Tauri updater
