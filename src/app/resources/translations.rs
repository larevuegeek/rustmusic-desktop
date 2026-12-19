//! Traductions de l'interface : les fichiers JSON de `ui/translations/`, embarqués et
//! installés comme catalogue de `karbon_ui::intl`, qui les lit (`t`, `t_with`, `t_count`).

use std::sync::{Once, OnceLock};

use karbon_ui::intl::{self, Catalog, Locale};

/// Les langues de l'interface ; la première sert de repli à une clé manquante.
const SOURCES: [(&str, &str, &str); 7] = [
    ("fr", "Français", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/fr.json"))),
    ("en", "English", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/en.json"))),
    ("es", "Español", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/es.json"))),
    ("de", "Deutsch", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/de.json"))),
    ("it", "Italiano", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/it.json"))),
    ("zh", "简体中文", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/zh.json"))),
    ("ru", "Русский", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/ru.json"))),
];

// Locale::parse renvoie l'anglais pour une langue inconnue de Karbon.
// Écarter ces langues avant l'ajout au catalogue pour préserver la table anglaise.
fn sources() -> impl Iterator<Item = (Locale, &'static str, &'static str)> {
    SOURCES.into_iter().filter_map(|(tag, label, text)| {
        let locale = Locale::parse(tag);
        (locale.tag() == tag).then_some((locale, label, text))
    })
}

/// Langues disponibles dans le sélecteur et pour le choix automatique.
pub(crate) fn languages() -> impl Iterator<Item = (&'static str, &'static str)> {
    sources().map(|(locale, label, _)| (locale.tag(), label))
}

/// Langue de l'interface quand aucune n'est choisie : la première des langues préférées
/// du système que l'appli connaît ; sinon l'anglais.
pub fn system_language() -> &'static str {
    static FOUND: OnceLock<&'static str> = OnceLock::new();
    FOUND.get_or_init(|| pick_language(&crate::core::system::system_language::preferred_languages()))
}

fn pick_language(tags: &[String]) -> &'static str {
    tags.iter()
        .filter_map(|tag| crate::core::system::system_language::primary_subtag(tag))
        .find_map(|code| languages().find(|(c, _)| *c == code).map(|(c, _)| c))
        .unwrap_or("en")
}

/// Choisit la langue (`language` des réglages ; inconnue, celle du système) des traductions
/// et des formats de `karbon_ui::intl` ; installe les traductions au premier appel.
pub fn set_language(code: &str) {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let mut catalog = Catalog::new();
        for (locale, _, text) in sources() {
            if let Err(e) = catalog.add(locale, text) {
                log::error!("Traductions {} illisibles : {e}", locale.tag());
            }
        }
        intl::set_catalog(catalog);
    });
    let code = languages().find(|(c, _)| *c == code).map_or_else(system_language, |(c, _)| c);
    intl::set_locale(Locale::parse(code));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_resolve_in_french_and_fall_back_to_the_key() {
        set_language("fr");
        assert_eq!(intl::t("nav.home"), "Accueil");
        assert_eq!(intl::t("cle.inconnue"), "cle.inconnue");
    }

    #[test]
    fn the_first_known_system_language_wins() {
        let tags = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(pick_language(&tags(&["de-DE", "en-US"])), "de");
        assert_eq!(pick_language(&tags(&["sv-SE", "it-IT"])), "it");
        assert_eq!(pick_language(&tags(&["zh-Hans-CN"])), "zh");
    }

    #[test]
    fn an_unknown_system_language_falls_back_to_english() {
        assert_eq!(pick_language(&["sv-SE".to_string()]), "en");
        assert_eq!(pick_language(&[]), "en");
        assert_eq!(pick_language(&["C.UTF-8".to_string()]), "en");
    }

    #[test]
    fn every_language_has_its_own_table() {
        let mut catalog = Catalog::new();
        for (locale, _, text) in sources() {
            catalog.add(locale, text).unwrap();
        }
        let has_russian = Locale::parse("ru").tag() == "ru";
        assert_eq!(catalog.locales().len(), SOURCES.len() - usize::from(!has_russian));
        assert_eq!(catalog.get(Locale::parse("en"), "nav.home"), Some("Home"));
        assert_ne!(catalog.get(Locale::parse("zh"), "nav.home"), Some("Home"));
        assert_eq!(Locale::parse("zh").relative_time_short(3 * 60), "3 分钟前");

        let preferred = pick_language(&["ru-RU".into(), "de-DE".into()]);
        let russian = languages().find(|(tag, _)| *tag == "ru");
        if has_russian {
            assert_eq!(russian, Some(("ru", "Русский")));
            assert_eq!(preferred, "ru");
            assert_eq!(catalog.get(Locale::parse("ru-RU"), "nav.home"), Some("Главная"));
        } else {
            assert_eq!(russian, None);
            assert_eq!(preferred, "de");
        }
    }

    #[test]
    fn russian_covers_the_english_catalog_and_standalone_months() {
        use serde_json::Value;

        fn check(en: &Value, ru: &Value, path: &str) {
            if let Some(entries) = en.as_object() {
                for (key, value) in entries {
                    check(value, &ru[key], &format!("{path}.{key}"));
                }
            } else {
                assert!(ru.as_str().is_some_and(|s| !s.trim().is_empty()), "{path}");
            }
        }

        let read = |code: &str| -> Value {
            let (_, _, text) = SOURCES.iter().find(|(tag, _, _)| *tag == code).unwrap();
            serde_json::from_str(text).unwrap()
        };
        let ru = read("ru");
        check(&read("en"), &ru, "ru");
        for month in 1..=12 {
            let name = &ru["dates"]["month_standalone"][month.to_string()];
            assert!(name.as_str().is_some_and(|s| !s.trim().is_empty()), "{month}");
        }
    }
}
