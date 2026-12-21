//! Langues préférées de l'utilisateur, telles que le système les donne, de la plus
//! voulue à la moins voulue (« sv-SE », « en-US », « zh_CN.UTF-8 »…).

/// Les étiquettes du système, dans l'ordre de préférence ; vide si rien n'est lisible.
pub fn preferred_languages() -> Vec<String> {
    platform::preferred_languages()
}

/// La langue d'une étiquette, en minuscules : « sv-SE » → « sv », « zh_CN.UTF-8 » → « zh ».
pub fn primary_subtag(tag: &str) -> Option<String> {
    let code = tag.split(['-', '_', '.', '@']).next()?.trim().to_ascii_lowercase();
    // « C » et « POSIX » : pas de langue choisie.
    if code.len() < 2 || code == "posix" || !code.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(code)
}

#[cfg(target_os = "windows")]
mod platform {
    use windows::core::PWSTR;
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    /// Langues d'affichage de Windows (Paramètres → Langue), séparées par des zéros.
    pub fn preferred_languages() -> Vec<String> {
        let mut count = 0u32;
        let mut len = 0u32;
        if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len) }.is_err() || len == 0 {
            return Vec::new();
        }
        let mut buffer = vec![0u16; len as usize];
        if unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(PWSTR(buffer.as_mut_ptr())), &mut len) }.is_err() {
            return Vec::new();
        }
        String::from_utf16_lossy(&buffer).split('\0').filter(|s| !s.is_empty()).map(str::to_string).collect()
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2_core_foundation::{CFLocale, CFString};

    /// Langues de Réglages système → Général → Langue et région.
    pub fn preferred_languages() -> Vec<String> {
        let Some(list) = CFLocale::preferred_languages() else { return Vec::new() };
        // Le tableau ne contient que des chaînes.
        let list = unsafe { list.cast_unchecked::<CFString>() };
        list.iter().map(|s| s.to_string()).collect()
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod platform {
    /// `LANGUAGE` (liste séparée par des deux-points), puis la locale des messages.
    pub fn preferred_languages() -> Vec<String> {
        let mut tags: Vec<String> = Vec::new();
        if let Ok(list) = std::env::var("LANGUAGE") {
            tags.extend(list.split(':').filter(|s| !s.is_empty()).map(str::to_string));
        }
        for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(v) = std::env::var(key) {
                if !v.is_empty() {
                    tags.push(v);
                    break;
                }
            }
        }
        tags
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_keeps_only_its_language() {
        assert_eq!(primary_subtag("sv-SE").as_deref(), Some("sv"));
        assert_eq!(primary_subtag("zh_CN.UTF-8").as_deref(), Some("zh"));
        assert_eq!(primary_subtag("zh-Hans-CN").as_deref(), Some("zh"));
        assert_eq!(primary_subtag("ru_RU.UTF-8").as_deref(), Some("ru"));
        assert_eq!(primary_subtag("de_DE@euro").as_deref(), Some("de"));
        assert_eq!(primary_subtag("FR").as_deref(), Some("fr"));
    }

    #[test]
    fn no_language_gives_nothing() {
        assert_eq!(primary_subtag("C"), None);
        assert_eq!(primary_subtag("C.UTF-8"), None);
        assert_eq!(primary_subtag("POSIX"), None);
        assert_eq!(primary_subtag(""), None);
    }
}
