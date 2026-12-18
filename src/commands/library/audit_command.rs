//! Inventaire de ce qu'il y a à corriger dans une bibliothèque.
//!
//! # Une seule requête
//! Chercher séparément les titres vides, les années manquantes, les albums
//! incohérents et les doublons ferait autant de parcours de la table. Sur une
//! bibliothèque de cinquante mille morceaux, c'est ce qui sépare un écran
//! instantané d'un écran qu'on n'ouvre plus.
//!
//! On lit donc tout une fois, en projetant les seules colonnes utiles, et
//! `tag_audit::audit` fait le reste en mémoire. Ce module-ci ne décide rien :
//! il traduit des lignes SQL en structures neutres, et rend des constats.

use serde::Serialize;
use crate::app::State;

use std::collections::HashMap;

use crate::core::tag_audit::albums::{worst_albums, AlbumOf};
use crate::core::tag_audit::audit::{self, TrackRow};
use crate::repository::library::library_audit_repository::LibraryAuditRepository;
use crate::app::platform::app_state::AppState;
use crate::helper::error::app_error::AppError;

/// Une catégorie de constat, telle que l'interface la reçoit.
#[derive(Debug, Serialize)]
pub struct AuditGroupView {
    /// Identifiant stable — c'est la clé de traduction côté interface.
    pub kind: String,
    pub severity: String,
    pub count: usize,
    /// Les fichiers concernés, à verser tels quels dans l'atelier.
    pub paths: Vec<String>,
    /// Quelques noms, pour que la ligne dise de quoi elle parle.
    pub samples: Vec<String>,
}

/// Un album à revoir, proposé par l'atelier vide.
#[derive(Debug, Serialize, Clone)]
pub struct AuditAlbum {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
    pub count: usize,
    /// Son constat le plus fréquent, et sa gravité.
    pub kind: String,
    pub severity: String,
}

/// Ce que l'écran « à corriger » affiche.
#[derive(Debug, Serialize)]
pub struct AuditReport {
    /// Nombre de morceaux passés en revue — le dénominateur de tout le reste.
    pub scanned: usize,
    pub groups: Vec<AuditGroupView>,
    /// Les albums qui ont le plus à corriger.
    pub albums: Vec<AuditAlbum>,
}

/// Passe une bibliothèque en revue.
pub async fn audit_library(
    state: State<'_, AppState>,
    library_id: i64,
) -> Result<AuditReport, AppError> {
    // `is_available = 1` : un fichier débranché avec le disque externe n'est
    // pas un fichier à corriger. Le signaler enverrait chercher des morceaux
    // que l'atelier ne saurait pas ouvrir.
    let rows = LibraryAuditRepository::scan(&state.pool, library_id)
        .await
        .map_err(AppError::from)?;

    let scanned = rows.len();
    let albums: HashMap<String, AlbumOf> = rows
        .iter()
        .filter_map(|r| {
            let id = r.album_id.clone()?;
            let cover = r.thumbnail_path.clone().filter(|p| !p.trim().is_empty());
            let album = AlbumOf {
                id,
                title: r.album_title.clone().or_else(|| r.album.clone()).unwrap_or_default(),
                artist: r.album_artist_name.clone().or_else(|| r.album_artist.clone()).or_else(|| r.artist.clone()).unwrap_or_default(),
                cover,
            };
            Some((r.path.clone(), album))
        })
        .collect();

    let tracks: Vec<TrackRow> = rows
        .into_iter()
        .map(|r| TrackRow {
            path: r.path,
            title: r.title.unwrap_or_default(),
            artist: r.artist.unwrap_or_default(),
            album: r.album.unwrap_or_default(),
            album_artist: r.album_artist.unwrap_or_default(),
            year: r.year.unwrap_or_default(),
            track_number: r.track_number.and_then(|n| u32::try_from(n).ok()),
            disc_number: r.disc_number.and_then(|n| u32::try_from(n).ok()),
            duration: r.duration,
            // Une vignette vide vaut absence : la colonne est renseignée à
            // la chaîne vide par certains chemins d'import.
            has_cover: r.thumbnail_path.is_some_and(|p| !p.trim().is_empty()),
            extension: r.extension.unwrap_or_default(),
        })
        .collect();

    // Le calcul est purement local et peut porter sur cinquante mille lignes :
    // sur la boucle asynchrone, il figerait tout le reste de l'application le
    // temps de s'exécuter.
    let (groups, worst) = tokio::task::spawn_blocking(move || {
        let groups = audit::analyse(&tracks);
        let worst = worst_albums(&groups, &albums, 5);
        (groups, worst)
    })
    .await
    .map_err(AppError::from)?;

    Ok(AuditReport {
        scanned,
        groups: groups
            .into_iter()
            .map(|g| AuditGroupView {
                kind: g.kind.to_string(),
                severity: g.severity.as_str().to_string(),
                count: g.paths.len(),
                paths: g.paths,
                samples: g.samples,
            })
            .collect(),
        albums: worst
            .into_iter()
            .map(|w| AuditAlbum {
                id: w.album.id,
                title: w.album.title,
                artist: w.album.artist,
                cover: w.album.cover,
                count: w.count,
                kind: w.kind.to_string(),
                severity: w.severity.as_str().to_string(),
            })
            .collect(),
    })
}
