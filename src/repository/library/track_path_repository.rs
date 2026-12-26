//! Le chemin d'un morceau, partout où il est stocké.
//!
//! # Sept tables, une seule fonction
//! `library_files`, `library_cache`, `recent_files`, `track_liked` et
//! `queue_tracks` portent chacune le chemin absolu du fichier. En oublier une
//! **orpheline en silence** : l'historique d'écoute, les « j'aime », le cache
//! d'analyse — ou, pour la file d'attente, rend le morceau illisible sans que
//! rien ne l'explique.
//!
//! C'est exactement ce qui est arrivé : `queue_tracks` manquait à l'inventaire
//! d'origine. Rassembler les cinq mises à jour dans une seule fonction est ce
//! qui empêche l'oubli de se reproduire — il n'y a plus qu'un endroit à
//! compléter le jour où une table de plus stockera un chemin.
//!
//! `library_dirs` et la pochette de bibliothèque en portent aussi, mais ce sont
//! des dossiers : ils ne bougent pas quand un fichier est renommé.

/// Nom de fichier seul.
fn file_name(path: &str) -> String {
    crate::core::cue::virtual_path::real_path(path).rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

/// Toutes les colonnes qui gardent un chemin absolu (fichiers et dossiers).
const PATH_COLUMNS: [(&str, &str); 8] = [
    ("library_dirs", "path"),
    ("library_files", "path"),
    ("library_cache", "path"),
    ("library_albums", "album_dir"),
    ("queue_tracks", "path"),
    ("recent_files", "path"),
    ("track_liked", "path"),
    ("track_loops", "path"),
];

/// Colonnes qui désignent une ligne de `library_cache`.
const CACHE_REFERENCES: [(&str, &str); 4] = [
    ("library_files", "cache_id"),
    ("library_tracks", "cache_id"),
    ("recent_files", "library_cache_id"),
    ("track_liked", "library_cache_id"),
];

/// Fiches de cache déjà sous `?2` (`twin`) dont le même fichier existe sous `?1` (`kept`).
const CACHE_TWINS: &str = "library_cache twin JOIN library_cache kept \
     ON kept.path = ?1 || substr(twin.path, length(?2) + 1) \
     WHERE substr(twin.path, 1, length(?2) + 1) = ?2 || '/'";

pub struct TrackPathRepository;

impl TrackPathRepository {
    /// Fait suivre un chemin dans toutes les tables qui le stockent.
    ///
    /// Prend un exécuteur et non un pool : l'appelant travaille dans une
    /// transaction, et les cinq mises à jour doivent y vivre ou n'avoir pas
    /// lieu. Une base qui décrirait une arborescence à moitié déplacée serait
    /// pire que l'échec.
    pub async fn repoint(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        from: &str,
        to: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE library_files SET path = ?, filename = ? WHERE path = ?")
            .bind(to)
            .bind(file_name(to))
            .bind(from)
            .execute(&mut **tx)
            .await?;

        sqlx::query("UPDATE library_cache SET path = ? WHERE path = ?")
            .bind(to)
            .bind(from)
            .execute(&mut **tx)
            .await?;

        sqlx::query("UPDATE recent_files SET path = ? WHERE path = ?")
            .bind(to)
            .bind(from)
            .execute(&mut **tx)
            .await?;

        sqlx::query("UPDATE track_liked SET path = ? WHERE path = ?")
            .bind(to)
            .bind(from)
            .execute(&mut **tx)
            .await?;

        sqlx::query("UPDATE queue_tracks SET path = ? WHERE path = ?")
            .bind(to)
            .bind(from)
            .execute(&mut **tx)
            .await?;

        // Boucle A-B : celle du fichier déplacé remplace une trace restée à la nouvelle place.
        sqlx::query("UPDATE OR REPLACE track_loops SET path = ? WHERE path = ?")
            .bind(to)
            .bind(from)
            .execute(&mut **tx)
            .await?;

        Ok(())
    }

    /// Parmi ces chemins, ceux que la base connaît déjà.
    ///
    /// `library_cache.path` et `recent_files.path` sont UNIQUE : renommer vers
    /// un chemin déjà enregistré — souvent la trace d'un fichier supprimé du
    /// disque mais pas de la bibliothèque — échouerait au milieu du lot. On le
    /// détecte donc à l'aperçu.
    pub async fn known(
        pool: &sqlx::SqlitePool,
        paths: &[String],
    ) -> Result<std::collections::HashSet<String>, sqlx::Error> {
        let mut known = std::collections::HashSet::new();
        if paths.is_empty() {
            return Ok(known);
        }

        // Par lots de cinq cents : SQLite plafonne le nombre de paramètres
        // liés, et un album de trente morceaux n'est pas la limite — une
        // bibliothèque entière, si.
        for chunk in paths.chunks(500) {
            let holders = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT path FROM library_cache WHERE path IN ({holders})
                 UNION SELECT path FROM recent_files WHERE path IN ({holders})"
            );
            let mut query = sqlx::query_as::<_, (String,)>(sqlx::AssertSqlSafe(sql));
            for path in chunk {
                query = query.bind(path);
            }
            for path in chunk {
                query = query.bind(path);
            }
            known.extend(query.fetch_all(pool).await?.into_iter().map(|r| r.0));
        }
        Ok(known)
    }
    /// Remplace `old` par `new` en tête des chemins (le dossier lui-même et son contenu), dans toutes
    /// les colonnes qui en portent. Rend le nombre de fichiers déplacés.
    pub async fn replace_prefix(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, old: &str, new: &str) -> Result<u64, String> {
        Self::merge_cache_twins(tx, old, new).await.map_err(|e| format!("library_cache : {e}"))?;
        let mut files = 0;
        for (table, column) in PATH_COLUMNS {
            // File, récents, likes et boucles : un doublon déjà présent sous le nouveau chemin
            // l'emporte, l'ancienne ligne reste sans conséquence.
            let ignore = matches!(table, "queue_tracks" | "recent_files" | "track_liked" | "track_loops");
            let sql = format!(
                "UPDATE {} {table} SET {column} = ?2 || substr({column}, length(?1) + 1) \
                 WHERE {column} = ?1 OR substr({column}, 1, length(?1) + 1) = ?1 || '/'{}",
                if ignore { "OR IGNORE" } else { "" },
                // Les albums séparés de ce dossier même : `<dossier>#split/2`.
                if column == "album_dir" { " OR substr(album_dir, 1, length(?1) + 7) = ?1 || '#split/'" } else { "" },
            );
            // Tables et colonnes viennent de la liste fixe ci-dessus ; les chemins sont liés.
            let done = sqlx::query(sqlx::AssertSqlSafe(sql))
                .bind(old)
                .bind(new)
                .execute(&mut **tx)
                .await
                .map_err(|e| format!("{table}.{column} : {e}"))?;
            if table == "library_files" {
                files = done.rows_affected();
            }
        }
        Ok(files)
    }

    /// Fichiers déjà lus sous le nouveau chemin (ouverts hors bibliothèque) : `library_cache.path` est
    /// UNIQUE, leur fiche ferait échouer la réécriture. La fiche de la bibliothèque reste. Les
    /// références suivent avant la suppression, qui sinon emporterait l'historique d'écoute (CASCADE).
    async fn merge_cache_twins(tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>, old: &str, new: &str) -> Result<(), sqlx::Error> {
        let mut statements: Vec<String> = CACHE_REFERENCES
            .iter()
            .map(|(table, column)| format!(
                "UPDATE {table} SET {column} = (SELECT kept.id FROM {CACHE_TWINS} AND twin.id = {table}.{column}) \
                 WHERE {column} IN (SELECT twin.id FROM {CACHE_TWINS})"
            ))
            .collect();
        statements.push(format!("DELETE FROM library_cache WHERE id IN (SELECT twin.id FROM {CACHE_TWINS})"));
        for sql in statements {
            // Tables et colonnes viennent de la liste fixe ci-dessus ; les chemins sont liés.
            sqlx::query(sqlx::AssertSqlSafe(sql)).bind(old).bind(new).execute(&mut **tx).await?;
        }
        Ok(())
    }
}
