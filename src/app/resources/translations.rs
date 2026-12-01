//! Traductions de l'interface : les fichiers JSON de `ui/translations/`, embarqués et
//! installés comme catalogue de `karbon_ui::intl`, qui les lit (`t`, `t_with`, `t_count`).

use std::sync::atomic::{AtomicU8, Ordering};

use karbon_ui::intl::{self, Catalog, Locale};

/// Les langues de l'interface ; la première sert de repli à une clé manquante.
const SOURCES: [(&str, &str); 6] = [
    ("fr", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/fr.json"))),
    ("en", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/en.json"))),
    ("es", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/es.json"))),
    ("de", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/de.json"))),
    ("it", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/it.json"))),
    ("zh", include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/zh.json"))),
];

/// Index de la langue courante dans `SOURCES` (0 = `fr`, repli). `karbon_ui::intl`
/// ramène `zh` à `English` pour le formatage ; on garde donc le code ici pour les
/// helpers qui doivent produire du texte chinois (temps relatif, etc.).
static LANGUAGE_INDEX: AtomicU8 = AtomicU8::new(0);

/// Choisit la langue (`language` des réglages ; inconnue, le français) des traductions
/// et des formats de `karbon_ui::intl` ; réinstalle les traductions.
///
/// `Locale::parse("zh")` rend `English` : le catalogue chinois occuperait la table
/// anglaise (`Catalog::add` remplace la table d'une langue), et l'anglais s'afficherait
/// en chinois. On n'installe donc le chinois que lorsqu'il est la langue courante ;
/// dans les autres cas la table anglaise reste l'anglais.
pub fn set_language(code: &str) {
    let (index, code) = SOURCES
        .iter()
        .enumerate()
        .find(|(_, (c, _))| *c == code)
        .map_or((0, "fr"), |(i, (c, _))| (i, *c));
    LANGUAGE_INDEX.store(index as u8, Ordering::Relaxed);
    let mut catalog = Catalog::new();
    for (tag, text) in SOURCES {
        if tag == "zh" && code != "zh" {
            continue;
        }
        if let Err(e) = catalog.add(Locale::parse(tag), text) {
            log::error!("Traductions {tag} illisibles : {e}");
        }
    }
    intl::set_catalog(catalog);
    intl::set_locale(Locale::parse(code));
}

/// Code de la langue courante (`"fr"`, `"en"`, `"zh"`…), pour les helpers qui
/// contournent les formats de `karbon_ui::intl`.
pub fn current_language() -> &'static str {
    SOURCES[LANGUAGE_INDEX.load(Ordering::Relaxed) as usize].0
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
}
