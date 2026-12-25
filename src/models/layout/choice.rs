/// Ce que devient le choix du dialogue en cours.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    PlayFile,
    PlayFolder,
    /// `handleAddFiles(libraryId, redirect)`.
    ImportFiles { library: i64, redirect: bool },
    /// `handleAddDirectory(libraryId, redirect)`.
    ImportFolder { library: i64, redirect: bool },
    /// Page d'import : la bibliothèque est créée après le choix.
    PageImport { folder: bool },
    /// Image du profil en cours de création ou d'édition.
    ProfileAvatar,
    /// Abonnements aux podcasts : lus depuis un fichier OPML, ou écrits dans un.
    OpmlImport,
    OpmlExport,
    /// Sauvegarde des réglages et playlists : écrite, ou relue (aperçu avant import).
    BackupExport,
    BackupImport,
    /// Listes .m3u ou .xspf d'un autre lecteur ; une playlist écrite en .m3u8.
    M3uImport,
    M3uExport(i64),
    /// Pochette d'un album choisie sur le disque.
    AlbumCover(String),
    /// Image ajoutée dans l'éditeur de tags ; pochette commune de l'édition multiple.
    TagImage(Option<usize>),
    BatchCover,
    /// Pochette de la sélection de l'Atelier.
    WorkshopCover,
    /// Dossier d'export des playlists ; la playlist dont l'activation l'a demandé.
    PlaylistExportDir(Option<i64>),
    /// Portrait de l'artiste de la fenêtre ouverte.
    ArtistPortrait,
}
