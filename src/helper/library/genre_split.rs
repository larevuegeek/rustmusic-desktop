//! Genres multiples : « Jazz; Funk » est-il un genre, ou deux ?
//!
//! Les séparateurs viennent du réglage `genre_delimiters`. Vides, un tag reste un seul genre,
//! écrit tel quel : c'est le comportement d'avant, gardé pour les bibliothèques existantes.
//! La découpe Rust et la découpe SQL donnent les mêmes noms (espaces seuls retirés, casse
//! ASCII comme `LOWER`), sinon une carte n'ouvrirait pas ce qu'elle annonce.

use std::sync::RwLock;

pub const DELIMITERS_KEY: &str = "genre_delimiters";
/// Séparateurs permis : ni `"` ni `\`, que la découpe SQL échappe.
pub const ALLOWED: &str = ";/,|";

static DELIMITERS: RwLock<String> = RwLock::new(String::new());

pub fn delimiters() -> String {
    DELIMITERS.read().map(|d| d.clone()).unwrap_or_default()
}

pub fn set_delimiters(value: &str) {
    if let Ok(mut d) = DELIMITERS.write() {
        *d = clean_delimiters(value);
    }
}

/// Les séparateurs permis, une fois chacun, dans l'ordre de `ALLOWED`.
pub fn clean_delimiters(value: &str) -> String {
    ALLOWED.chars().filter(|c| value.contains(*c)).collect()
}

/// Clé d'un genre : minuscules ASCII, comme `LOWER` de SQLite.
pub fn genre_key(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// Les genres d'un tag avec les séparateurs du réglage.
pub fn split_genres(raw: &str) -> Vec<String> {
    split_genres_with(raw, &delimiters())
}

/// Les genres d'un tag : sans séparateur, le tag entier, tel quel ; sinon les parts non vides,
/// sans leurs espaces, chacune une fois (la première orthographe gagne).
pub fn split_genres_with(raw: &str, delimiters: &str) -> Vec<String> {
    let delimiters = clean_delimiters(delimiters);
    if delimiters.is_empty() {
        return vec![raw.to_string()];
    }
    // Comme la découpe SQL : un caractère de contrôle rend le JSON invalide, le tag reste entier.
    if raw.chars().any(|c| c < ' ') {
        let whole = raw.trim_matches(' ');
        return if whole.is_empty() { Vec::new() } else { vec![whole.to_string()] };
    }
    let mut out: Vec<String> = Vec::new();
    for part in raw.split(|c| delimiters.contains(c)) {
        let part = part.trim_matches(' ');
        if !part.is_empty() && !out.iter().any(|o| genre_key(o) == genre_key(part)) {
            out.push(part.to_string());
        }
    }
    out
}

/// Un champ de genre de plus dans un même fichier (champs GENRE répétés, valeurs ID3v2.4) :
/// ajouté après « ; » quand le point-virgule sépare les genres, sauf s'il y est déjà ; sinon il
/// remplace le précédent, comme avant.
pub fn add_genre_value(previous: Option<String>, value: &str, delimiters: &str) -> String {
    match previous {
        Some(p) if delimiters.contains(';') && !p.trim().is_empty() => {
            let v = value.trim();
            if v.is_empty() || p.split(';').any(|x| x.trim().eq_ignore_ascii_case(v)) {
                p
            } else {
                format!("{p}; {v}")
            }
        }
        _ => value.to_string(),
    }
}

/// Découpe SQL d'une colonne : la source à joindre (`json_each`, alias `gs`) et l'expression
/// du nom, NULL pour une part vide.
pub fn genre_split_sql(col: &str) -> (String, String) {
    genre_split_sql_with(col, &delimiters())
}

pub fn genre_split_sql_with(col: &str, delimiters: &str) -> (String, String) {
    let delimiters = clean_delimiters(delimiters);
    if delimiters.is_empty() {
        return (format!("json_each(json_array({col})) gs"), "gs.value".into());
    }
    // Chaque séparateur devient `","` dans un tableau JSON ; un texte que l'échappement ne rend
    // pas valide (caractère de contrôle) reste entier.
    let mut s = format!(r#"REPLACE(REPLACE({col}, '\', '\\'), '"', '\"')"#);
    // La virgule d'abord : les remplacements suivants insèrent des virgules.
    let mut ordered: Vec<char> = delimiters.chars().collect();
    ordered.sort_by_key(|c| *c != ',');
    for c in ordered {
        s = format!(r#"REPLACE({s}, '{c}', '","')"#);
    }
    let j = format!(r#"('["' || {s} || '"]')"#);
    (
        format!("json_each(CASE WHEN json_valid({j}) THEN {j} ELSE json_array({col}) END) gs"),
        "NULLIF(TRIM(gs.value), '')".into(),
    )
}

