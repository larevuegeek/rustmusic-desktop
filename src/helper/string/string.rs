use unidecode::unidecode;

pub fn normalize_name(name: &str) -> String {
    let mut normalized: String = name.trim().to_lowercase();
    
    // Articles à enlever
    let articles = [
        "the ", "a ", "an ",
        "le ", "la ", "les ", "l'",
        "el ", "los ", "las ",
        "der ", "die ", "das ",
        "il ", "lo ", "i ",
    ];
    
    for article in articles {
        if normalized.starts_with(article) {
            normalized = normalized.strip_prefix(article).unwrap().to_string();
            break;
        }
    }
    
    // Retirer les accents
    let normalized: String = unidecode(&normalized);
    
    // Enlever caractères spéciaux et normaliser espaces
    normalized
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Les lettres latines accentuées ramenées à leur lettre de base (« é » → « e »,
/// « Đ » → « D », « ờ » → « o », « æ » → « ae ») ; les autres écritures restent telles
/// quelles, pour ne pas mêler une translittération à l'alphabet latin.
pub fn fold_latin(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if ('\u{00C0}'..='\u{024F}').contains(&c) || ('\u{1E00}'..='\u{1EFF}').contains(&c) {
            match unidecode::unidecode_char(c) {
                "" => out.push(c),
                folded => out.push_str(folded),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Clé de tri d'un titre de morceau (`title_normalized`) : sans accents latins, en minuscules.
pub fn sort_title(title: &str) -> String {
    fold_latin(title).to_lowercase()
}

pub fn normalize_sort_name(name: &str) -> String {
    let name = name.trim();
    
    // Articles à déplacer à la fin (multilingues)
    let articles = [
        "The ", "the ",
        "A ", "a ",
        "An ", "an ",
        "Le ", "le ",
        "La ", "la ",
        "Les ", "les ",
        "L'", "l'",
        "El ", "el ",
        "Los ", "los ",
        "Las ", "las ",
        "Der ", "der ",
        "Die ", "die ",
        "Das ", "das ",
        "Il ", "il ",
        "Lo ", "lo ",
        "I ", "i ",
    ];
    
    for article in articles {
        if let Some(stripped) = name.strip_prefix(article) {
            let article_clean = article.trim();
            let article_capitalized = format!(
                "{}{}",
                article_clean.chars().next().unwrap().to_uppercase(),
                &article_clean[1..]
            );
            return format!("{}, {}", stripped, article_capitalized);
        }
    }
    
    // Pas d'article, retourne tel quel
    name.to_string()
}

/// Split un champ artiste brut en artistes individuels.
///
/// Gère les séparateurs courants dans les tags audio :
/// - `\0` (ID3v2.4 multi-value)
/// - `;`  (toujours safe)
/// - ` / ` (avec espaces — préserve "AC/DC")
/// - `feat.` / `ft.` / `featuring` (artiste principal + featured)
/// - ` vs. ` / ` vs `
/// - `,` seulement si pas de `&` dans le string (évite "Crosby, Stills & Nash")
///   et si chaque segment a 2+ mots (évite les faux positifs)
pub fn split_artists(raw: &str) -> Vec<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return vec![];
    }

    // 1. Null byte (ID3v2.4 multi-value standard)
    if raw.contains('\0') {
        return raw.split('\0')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }

    // 2. Point-virgule
    if raw.contains(';') {
        return raw.split(';')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }

    // 3. " / " avec espaces (pas AC/DC, pas Guns N'/Roses)
    if raw.contains(" / ") {
        return raw.split(" / ")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }

    // 4. feat./ft./featuring → principal + featured
    // (?i) = case insensitive, \s+ = whitespace obligatoire autour
    let feat_patterns = [" feat. ", " feat ", " ft. ", " ft ", " featuring "];
    for pat in feat_patterns {
        if let Some(pos) = raw.to_lowercase().find(pat) {
            let before = raw[..pos].trim().to_string();
            let after = raw[pos + pat.len()..].trim().to_string();
            let mut result = vec![];
            if !before.is_empty() { result.push(before); }
            if !after.is_empty() { result.push(after); }
            if !result.is_empty() { return result; }
        }
    }

    // 5. " vs " / " vs. "
    let vs_patterns = [" vs. ", " vs "];
    for pat in vs_patterns {
        if let Some(pos) = raw.to_lowercase().find(pat) {
            let before = raw[..pos].trim().to_string();
            let after = raw[pos + pat.len()..].trim().to_string();
            let mut result = vec![];
            if !before.is_empty() { result.push(before); }
            if !after.is_empty() { result.push(after); }
            if !result.is_empty() { return result; }
        }
    }

    // 6. Virgule — prudent
    //    Ne PAS splitter si le string contient aussi '&' (pattern groupe : "Crosby, Stills & Nash")
    //    Ne splitter que si chaque segment a 2+ mots (évite faux positifs)
    if raw.contains(',') && !raw.contains('&') {
        let parts: Vec<String> = raw.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.len() >= 2 && parts.iter().all(|p| p.split_whitespace().count() >= 2) {
            return parts;
        }
    }

    // 7. Aucun split
    vec![raw.to_string()]
}

pub fn normalize_year(date: Option<String>) -> Option<String> {
    date.and_then(|d| {
        // « 23/08/2019 » : l'année est à la fin.
        let last = d.trim().rsplit(['/', '.', '-']).next().filter(|part| part.len() == 4 && d.trim().len() == 10);
        let year: String = last.unwrap_or(&d).chars().take(4).collect();
        if year.len() == 4 && year.chars().all(|c| c.is_ascii_digit()) && plausible_year(&year) {
            Some(year)
        } else {
            None
        }
    })
}
/// Année lisible et pas plus loin que l'an prochain (un jour-mois « 2802 » n'en est pas une, #99).
pub fn plausible_year(year: &str) -> bool {
    use chrono::Datelike;
    year.trim().parse::<i32>().is_ok_and(|y| y <= chrono::Local::now().year() + 1)
}

/// Le titre, sinon le nom du fichier sans extension, sinon le repli.
pub fn display_title(title: Option<&str>, path: &str, fallback: &str) -> String {
    if let Some(t) = title.filter(|t| !t.trim().is_empty()) {
        return t.to_string();
    }
    let path = crate::core::cue::virtual_path::real_path(path);
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    if stem.trim().is_empty() {
        fallback.to_string()
    } else {
        stem.to_string()
    }
}

/// `hue()` de `helper/tools/hue.ts` : une teinte stable (0–359) pour un texte, qui
/// colore un genre, un mix ou une vignette (`style:--h`).
pub fn hue(text: &str) -> f32 {
    let mut h: u32 = 0;
    for unit in text.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    (h % 360) as f32
}

/// L'initiale d'un nom, en majuscule (vignette sans image) ; vide pour un nom vide.
pub fn initial(text: &str) -> String {
    text.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
}

/// Texte comparé par les recherches : minuscules, apostrophes courbes ramenées à « ' » (#95).
pub fn search_fold(text: &str) -> String {
    text.to_lowercase().replace(['’', '‘', 'ʼ', '`', '´'], "'")
}

/// Où se trouve `wanted` dans `text`, sans tenir compte des majuscules, des accents latins ni du
/// genre d'apostrophe : les octets à surligner.
pub fn find_folded(text: &str, wanted: &str) -> Option<std::ops::Range<usize>> {
    let fold = |t: &str| fold_latin(&search_fold(t));
    let wanted = fold(wanted.trim());
    if wanted.is_empty() {
        return None;
    }
    // Chaque octet du texte replié garde la place de sa lettre d'origine (« œ » en donne deux).
    let mut folded = String::with_capacity(text.len());
    let mut origin = Vec::with_capacity(text.len());
    for (at, letter) in text.char_indices() {
        folded.push_str(&fold(&text[at..at + letter.len_utf8()]));
        origin.resize(folded.len(), at..at + letter.len_utf8());
    }
    let start = folded.find(&wanted)?;
    Some(origin[start].start..origin[start + wanted.len() - 1].end)
}

/// Motif LIKE `%texte%` : l'apostrophe y devient `_` (un caractère), pour trouver « ' » comme « ’ ».
pub fn search_like(text: &str) -> String {
    format!("%{}%", search_fold(text.trim()).replace('\'', "_"))
}

#[cfg(test)]
mod display_tests {
    use super::*;

    #[test]
    fn searches_ignore_the_kind_of_apostrophe() {
        assert_eq!(search_fold("D’Angelo"), search_fold("d'angelo"));
        assert_eq!(search_like(" D'Angelo "), "%d_angelo%");
        assert_eq!(search_like("Nirvana"), "%nirvana%");
    }

    #[test]
    fn a_text_is_found_whatever_its_case_and_accents() {
        let found = |text: &'static str, wanted: &str| find_folded(text, wanted).map(|r| &text[r]);
        assert_eq!(found("Été 2026", "ete"), Some("Été"));
        assert_eq!(found("Pour la route", " ROU "), Some("rou"));
        assert_eq!(found("Chœurs", "oeu"), Some("œu"));
        assert_eq!(found("L’été", "l'e"), Some("L’é"));
        assert_eq!(found("東京の夜", "京"), Some("京"));
        assert_eq!(found("Jazz", "rock"), None);
        assert_eq!(found("Jazz", "  "), None);
    }

    #[test]
    fn titles_and_hues_follow_the_frontend_helpers() {
        assert_eq!(display_title(None, r"D:\Music\4 Stairway.flac", "?"), "4 Stairway");
        assert_eq!(display_title(Some("  "), "", "?"), "?");
        assert_eq!(hue("pop"), 305.);
        assert_eq!(hue("rock"), 341.);
    }

    #[test]
    fn latin_letters_lose_their_accents_other_scripts_stay() {
        assert_eq!(sort_title("Đôi Bờ"), "doi bo");
        assert_eq!(sort_title("Địa Đàng"), "dia dang");
        assert_eq!(sort_title("Élise, Œuvre, Straße"), "elise, oeuvre, strasse");
        assert_eq!(sort_title("Łódź"), "lodz");
        assert_eq!(sort_title("東京 Ποτάμι"), "東京 ποτάμι");
    }

    #[test]
    fn vietnamese_titles_sort_among_their_letter() {
        let mut titles = ["Đôi Bờ", "Zombie", "Tình Khúc Vàng", "Dancing", "Địa Đàng", "Em"];
        titles.sort_by_key(|t| sort_title(t));
        assert_eq!(titles, ["Dancing", "Địa Đàng", "Đôi Bờ", "Em", "Tình Khúc Vàng", "Zombie"]);
    }
}
