//! Noms des tags libres (`custom_tags`).
//!
//! La 0.5 les rangeait sous la clé brute de symphonia (frame ID3, atome MP4, nom Vorbis
//! ou APE tel qu'écrit) ; la 0.6 sous le nom canonique de karbon-audio, et certains
//! sont passés dans un champ dédié de `AudioTags`. Une piste en base et une piste relue
//! doivent répondre pareil : ce module est le seul endroit qui fait le lien.

use serde_json::Value;

/// Un même tag : son champ dédié de `AudioTags` s'il en a un, puis ses noms en
/// majuscules, celui de karbon-audio en premier.
const GROUPS: &[(Option<&str>, &[&str])] = &[
    // Passés dans un champ dédié avec karbon-audio.
    (Some("publisher"), &["LABEL", "ORGANIZATION", "PUBLISHER", "TPUB", "©PUB", "©LAB"]),
    (Some("language"), &["LANGUAGE", "TLAN"]),
    (Some("media_type"), &["MEDIA", "TMED"]),
    (Some("isrc"), &["ISRC", "TSRC", "©ISR"]),
    (Some("encoded_by"), &["ENCODEDBY", "ENCODED-BY", "ENCODED BY", "ENCODED_BY", "ENCODER", "TENC", "©ENC", "©TOO"]),
    (Some("encoding_settings"), &["ENCODERSETTINGS", "ENCODER SETTINGS", "ENCODING", "TSSE"]),
    (Some("conductor"), &["CONDUCTOR", "TPE3", "©CON"]),
    (Some("lyricist"), &["LYRICIST", "TEXT"]),
    (Some("remix_artist"), &["REMIXER", "TPE4"]),
    (Some("arranged_by"), &["ARRANGER", "©ARG"]),
    (Some("interpreted_by"), &["PERFORMER"]),
    (Some("mood"), &["MOOD", "TMOO"]),
    (Some("subtitle"), &["SUBTITLE", "TIT3", "©ST3"]),
    (Some("key"), &["KEY", "INITIALKEY", "INITIAL_KEY", "TKEY"]),
    (Some("lyrics"), &["LYRICS", "UNSYNCEDLYRICS", "UNSYNCED LYRICS", "USLT", "©LYR"]),
    (Some("compilation"), &["COMPILATION", "TCMP", "CPIL"]),
    // Restés libres, sous un autre nom.
    (None, &["GROUPING", "TIT1", "GRP1", "©GRP"]),
    (None, &["TITLESORT", "TSOT", "SONM"]),
    (None, &["ALBUMSORT", "TSOA", "SOAL"]),
    (None, &["ARTISTSORT", "TSOP", "SOAR", "ARTIST SORT"]),
    (None, &["ALBUMARTISTSORT", "TSO2", "SOAA"]),
    (None, &["COMPOSERSORT", "TSOC", "SOCO"]),
    (None, &["DISCSUBTITLE", "TSST"]),
    (None, &["MOVEMENTNAME", "MVNM", "©MVN"]),
    (None, &["MOVEMENT", "MVIN", "©MVI"]),
    (None, &["WORK", "©WRK"]),
    (None, &["ORIGINALDATE", "TDOR", "TORY"]),
    (None, &["BARCODE", "EAN/UPC", "UPC"]),
    (None, &["CATALOGNUMBER", "CATALOG", "LABELNO"]),
    (None, &["DESCRIPTION", "DESC"]),
    (None, &["PRODUCER", "©PRD"]),
];

/// Préfixes ôtés : `TXXX:` (karbon-audio), `com.apple.iTunes:` (MP4 lu par la 0.5).
const PREFIXES: [&str; 2] = ["TXXX:", "COM.APPLE.ITUNES:"];

/// Le même nettoyage que `bare`, en SQL, sur la clé d'une paire de `custom_tags`.
const SQL_BARE: &str = "(CASE \
    WHEN UPPER(TRIM(json_extract(je.value, '$[0]'))) LIKE 'TXXX:%' THEN SUBSTR(UPPER(TRIM(json_extract(je.value, '$[0]'))), 6) \
    WHEN UPPER(TRIM(json_extract(je.value, '$[0]'))) LIKE 'COM.APPLE.ITUNES:%' THEN SUBSTR(UPPER(TRIM(json_extract(je.value, '$[0]'))), 18) \
    ELSE UPPER(TRIM(json_extract(je.value, '$[0]'))) END)";

/// Le nom sans préfixe ni espaces autour, en majuscules ASCII (comme `UPPER` de SQLite).
fn bare(name: &str) -> String {
    let upper = name.trim_matches(' ').to_ascii_uppercase();
    PREFIXES.iter().find_map(|p| upper.strip_prefix(p)).map_or(upper.clone(), str::to_string)
}

fn group_of(bare: &str) -> Option<&'static (Option<&'static str>, &'static [&'static str])> {
    GROUPS.iter().find(|(_, names)| names.contains(&bare))
}

/// Nom canonique d'un tag libre : sans casse ni préfixe, nom de karbon-audio pour un ancien nom.
pub fn canonical(name: &str) -> String {
    let bare = bare(name);
    group_of(&bare).map_or(bare, |(_, names)| names[0].to_string())
}

/// Ce que désigne une clé de colonne, de tri ou de règle (`custom:Nom` ou champ de `AudioTags`).
#[derive(Debug, PartialEq)]
pub enum TagRef {
    /// Champ de `AudioTags` sans tag libre équivalent.
    Field(String),
    /// Tag libre (nom canonique), et le champ dédié qui le porte désormais.
    Custom { field: Option<&'static str>, name: String, names: &'static [&'static str] },
}

pub fn lookup(key: &str) -> TagRef {
    if let Some(name) = key.strip_prefix("custom:") {
        let bare = bare(name);
        return match group_of(&bare) {
            Some((field, names)) => TagRef::Custom { field: *field, name: names[0].to_string(), names },
            None => TagRef::Custom { field: None, name: bare, names: &[] },
        };
    }
    match GROUPS.iter().find(|(field, _)| *field == Some(key)) {
        Some((field, names)) => TagRef::Custom { field: *field, name: names[0].to_string(), names },
        None => TagRef::Field(key.to_string()),
    }
}

/// Clé proposée dans les listes (colonnes, règles) : le champ dédié, sinon `custom:` et le nom canonique.
pub fn proposal_key(key: &str) -> String {
    match lookup(key) {
        TagRef::Field(field) => field,
        TagRef::Custom { field: Some(field), .. } => field.to_string(),
        TagRef::Custom { name, .. } => format!("custom:{name}"),
    }
}

/// Valeur d'un tag dans le JSON des tags d'une piste : champ dédié d'abord, sinon tag libre.
pub fn read(tags: &Value, key: &str) -> Option<String> {
    let (field, custom) = match lookup(key) {
        TagRef::Field(field) => (Some(field), None),
        TagRef::Custom { field, name, .. } => (field.map(str::to_string), Some(name)),
    };
    let named = field.and_then(|f| match tags.get(f.as_str())? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    });
    named.or_else(|| {
        let name = custom?;
        tags.get("custom_tags")?.as_array()?.iter().find_map(|pair| {
            let pair = pair.as_array()?;
            let value = pair.get(1)?.as_str().filter(|v| !v.trim().is_empty())?;
            (canonical(pair.first()?.as_str()?) == name).then(|| value.to_string())
        })
    })
}

/// Expression SQL de la valeur d'un tag (alias `lt`) et la seule valeur à lier.
///
/// Le nom venu d'un fichier ne rejoint jamais le texte : il part lié ; seuls les noms
/// et champs de `GROUPS` y figurent en clair.
pub fn sql_value(key: &str) -> (String, String) {
    match lookup(key) {
        TagRef::Field(field) => ("json_extract(lt.tags, ?)".to_string(), format!("$.{field}")),
        TagRef::Custom { field, name, names } => {
            let known: String = names.iter().map(|n| format!(", '{}'", n.replace('\'', "''"))).collect();
            let custom = format!(
                "(SELECT json_extract(je.value, '$[1]') \
                  FROM json_each(json_extract(lt.tags, '$.custom_tags')) je \
                  WHERE {SQL_BARE} IN (?{known}) LIMIT 1)"
            );
            let sql = match field {
                Some(field) => format!("COALESCE(NULLIF(json_extract(lt.tags, '$.{field}'), ''), {custom})"),
                None => custom,
            };
            (sql, name)
        }
    }
}

#[cfg(test)]
#[path = "tag_alias_tests.rs"]
mod tests;
