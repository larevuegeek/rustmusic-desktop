//! Tri des albums : clé de tri (articles écartés), lettre d'index, ordre naturel.

use crate::mapper::tracks::track_list::LETTERS;

/// Sans accents, sans article de tête, en minuscules.
pub fn sort_key(text: &str) -> String {
    let folded = crate::helper::string::string::fold_latin(text).trim().to_lowercase();
    for article in ["the ", "le ", "la ", "les ", "l'"] {
        if let Some(rest) = folded.strip_prefix(article) {
            return rest.trim_start().to_string();
        }
    }
    folded
}

/// La première lettre de la clé, `#` sinon.
pub fn sort_letter(text: &str) -> &'static str {
    let c = sort_key(text).chars().next().map(|c| c.to_ascii_uppercase());
    match c {
        Some(c @ 'A'..='Z') => LETTERS[(c as u8 - b'A') as usize + 1],
        _ => "#",
    }
}

/// Comparaison naturelle, les chiffres lus comme des nombres : « 2 » avant « 10 ».
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let n: String = std::iter::from_fn(|| x.next_if(|c| c.is_ascii_digit())).collect();
                let m: String = std::iter::from_fn(|| y.next_if(|c| c.is_ascii_digit())).collect();
                let order = n.trim_start_matches('0').len().cmp(&m.trim_start_matches('0').len()).then(n.cmp(&m));
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
            }
            (Some(c), Some(d)) => {
                let order = c.to_lowercase().cmp(d.to_lowercase());
                if order != std::cmp::Ordering::Equal {
                    return order;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Par année dans le sens choisi ; les albums sans date restent en fin de liste.
pub fn year_cmp(a: Option<i32>, b: Option<i32>, asc: bool) -> std::cmp::Ordering {
    match (a.filter(|y| *y > 0), b.filter(|y| *y > 0)) {
        (Some(x), Some(y)) if asc => x.cmp(&y),
        (Some(x), Some(y)) => y.cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

/// Un tri retenu dans les réglages : « asc:clé » ou « desc:clé ».
pub fn sort_setting(key: &str, asc: bool) -> String {
    format!("{}:{key}", if asc { "asc" } else { "desc" })
}

/// Le tri retenu (clé, sens croissant), s'il est lisible.
pub fn read_sort_setting(value: &str) -> Option<(String, bool)> {
    let (dir, key) = value.split_once(':')?;
    let asc = match dir {
        "asc" => true,
        "desc" => false,
        _ => return None,
    };
    (!key.is_empty()).then(|| (key.to_string(), asc))
}
