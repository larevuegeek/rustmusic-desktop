//! Traductions de l'interface : les fichiers JSON de `ui/translations/`, embarqués et
//! installés comme catalogue de `karbon_ui::intl`, qui les lit (`t`, `t_with`, `t_count`).

use std::sync::{Once, OnceLock};

use karbon_ui::intl::{self, Catalog, Locale};

/// Les langues de l'interface ; la première sert de repli à une clé manquante.
const SOURCES: [(&str, &str); 7] = [
    ("fr", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/fr.json"))),
    ("en", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/en.json"))),
    ("es", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/es.json"))),
    ("de", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/de.json"))),
    ("it", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/it.json"))),
    ("zh", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/zh.json"))),
    ("ru", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/ru.json"))),
];

/// Langue de l'interface quand aucune n'est choisie : la première des langues préférées
/// du système que l'appli connaît ; sinon l'anglais.
pub fn system_language() -> &'static str {
    static FOUND: OnceLock<&'static str> = OnceLock::new();
    FOUND.get_or_init(|| pick_language(&crate::core::system::system_language::preferred_languages()))
}

fn pick_language(tags: &[String]) -> &'static str {
    tags.iter()
        .filter_map(|tag| crate::core::system::system_language::primary_subtag(tag))
        .find_map(|code| SOURCES.iter().find(|(c, _)| *c == code).map(|(c, _)| *c))
        .unwrap_or("en")
}

/// Choisit la langue (`language` des réglages ; inconnue, celle du système) des traductions
/// et des formats de `karbon_ui::intl` ; installe les traductions au premier appel.
pub fn set_language(code: &str) {
    install();
    let code = SOURCES.iter().find(|(c, _)| *c == code).map_or_else(system_language, |(c, _)| c);
    intl::set_locale(Locale::parse(code));
}

/// Installe les traductions une fois, sans changer de langue.
pub(crate) fn install() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let mut catalog = Catalog::new();
        for (tag, text) in SOURCES {
            if let Err(e) = catalog.add(Locale::parse(tag), text) {
                log::error!("Traductions {tag} illisibles : {e}");
            }
        }
        intl::set_catalog(catalog);
    });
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
        assert_eq!(pick_language(&tags(&["ru_RU.UTF-8"])), "ru");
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
        for (tag, text) in SOURCES {
            catalog.add(Locale::parse(tag), text).unwrap();
        }
        assert_eq!(catalog.locales().len(), SOURCES.len());
        assert_eq!(catalog.get(Locale::parse("en"), "nav.home"), Some("Home"));
        assert_ne!(catalog.get(Locale::parse("zh"), "nav.home"), Some("Home"));
        assert_eq!(Locale::parse("zh").relative_time_short(3 * 60), "3 分钟前");
        assert_eq!(catalog.get(Locale::Russian, "nav.home"), Some("Главная"));
    }

    fn keys(text: &str) -> Vec<String> {
        fn walk(value: &serde_json::Value, prefix: &str, out: &mut Vec<String>) {
            match value {
                serde_json::Value::Object(map) => {
                    for (k, v) in map {
                        walk(v, &if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") }, out);
                    }
                }
                _ => out.push(prefix.to_string()),
            }
        }
        let mut out = Vec::new();
        walk(&serde_json::from_str(text).unwrap(), "", &mut out);
        out
    }

    /// Chaque clé de l'anglais existe partout ; seules les formes `_one`, `_few` et
    /// `_many` du russe s'y ajoutent.
    #[test]
    fn every_catalog_has_every_english_key() {
        let english = keys(SOURCES[1].1);
        for (tag, text) in SOURCES {
            let own = keys(text);
            let missing: Vec<_> = english.iter().filter(|k| !own.contains(k)).collect();
            assert!(missing.is_empty(), "{tag} : clés absentes {missing:?}");
            let extra: Vec<_> = own.iter().filter(|k| !english.contains(k)).collect();
            if tag == "ru" {
                let odd: Vec<_> = extra.iter().filter(|k| !["_one", "_few", "_many"].iter().any(|s| k.ends_with(s))).collect();
                assert!(odd.is_empty(), "ru : clés en trop {odd:?}");
                assert!(extra.iter().all(|k| english.contains(&k.rsplit_once('_').unwrap().0.to_string())), "ru : forme sans clé de base");
            } else {
                assert!(extra.is_empty(), "{tag} : clés en trop {extra:?}");
            }
        }
    }
}
