//! Textes comptés : la forme du nombre (`one`, `other`), et en russe `other_few` ou
//! `other_many` quand le catalogue les a, comme `intl::t_count` ; aussi `other_one`,
//! pour un mot seul que les autres langues gardent au pluriel (« треков » → « трек »).

use karbon_ui::intl::{self, Locale, Plural};

/// Le texte de `n` dans sa forme, `{n}` remplacé par le nombre ; une clé sans `{n}` donne
/// le mot seul. Hors russe, singulier pour 1 seulement, comme avant (« 0 titres »).
pub fn count<N: TryInto<i64>>(n: N, one: &str, other: &str) -> String {
    count_in(intl::locale(), n.try_into().unwrap_or(i64::MAX), one, other)
}

/// [`count`] dans une langue donnée, sans toucher à la langue courante (tests).
pub fn count_in(locale: Locale, n: i64, one: &str, other: &str) -> String {
    let Some(catalog) = intl::catalog() else { return other.to_string() };
    let suffix = match locale.plural(n) {
        Plural::Few => "few",
        Plural::Many => "many",
        // Russe : `one` vaut aussi pour 21, 31…
        Plural::One if locale == Locale::Russian => "one",
        _ => return catalog.text(locale, if n == 1 { one } else { other }).replace("{n}", &locale.number(n)),
    };
    // Seul le russe a ces clés ; sans elles, `other` (ou `one` pour un).
    let own = format!("{other}_{suffix}");
    let key = if catalog.get(locale, &own).is_some() {
        own.as_str()
    } else if suffix == "one" {
        one
    } else {
        other
    };
    catalog.text(locale, key).replace("{n}", &locale.number(n))
}

/// [`count`] avec d'autres valeurs (`{total}`, `{name}`…).
pub fn count_with<N: TryInto<i64>>(n: N, one: &str, other: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(count(n, one, other), |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
}

/// « 12 titres » : le nombre, puis le mot de clés sans `{n}`.
pub fn number_word<N: TryInto<i64>>(n: N, one: &str, other: &str) -> String {
    let n = n.try_into().unwrap_or(i64::MAX);
    format!("{} {}", intl::number(n), count(n, one, other))
}

/// [`number_word`] en deux morceaux (nombre, mot), pour les gabarits qui les stylent à part.
pub fn number_and_word<N: TryInto<i64>>(n: N, one: &str, other: &str) -> (String, String) {
    let n = n.try_into().unwrap_or(i64::MAX);
    (intl::number(n), count(n, one, other))
}

/// Note en étoiles pour les lecteurs d'écran : « 1 étoile », « 3 étoiles et demie ».
pub fn stars(value: f64) -> String {
    let whole = value.floor() as i64;
    match (whole, value.fract() > 0.) {
        (0, true) => intl::t("actions.stars_half"),
        (1, true) => intl::t("actions.stars_one_half"),
        (n, true) => intl::t_with("actions.stars_n_half", &[("n", &intl::number(n))]),
        (n, false) => count(n, "actions.stars_one", "actions.stars_n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::resources::translations::install;

    #[test]
    fn russian_counts_take_one_few_or_many() {
        install();
        let ru = |n| count_in(Locale::Russian, n, "home.track_one", "home.tracks_n");
        assert_eq!(ru(1), "1 трек");
        assert_eq!(ru(21), "21 трек");
        assert_eq!(ru(3), "3 трека");
        assert_eq!(ru(22), "22 трека");
        assert_eq!(ru(11), "11 треков");
        assert_eq!(ru(0), "0 треков");
        // Mot seul après le nombre, et clés `_many` des autres langues.
        assert_eq!(count_in(Locale::Russian, 24, "library_head.albums_one", "library_head.albums_n"), "альбома");
        assert_eq!(count_in(Locale::Russian, 3, "workshop.track_one", "workshop.track_many"), "трека");
        assert_eq!(count_in(Locale::Russian, 5, "workshop.track_one", "workshop.track_many"), "треков");
        assert_eq!(count_in(Locale::Russian, 2, "tags.changed_one", "tags.changed_other"), "поля изменены");
    }

    /// Un mot que les autres langues gardent au pluriel (« 1 tracks ») a ses trois
    /// formes en russe.
    #[test]
    fn russian_overrides_a_shared_plural_word() {
        install();
        let ru = |n| count_in(Locale::Russian, n, "library.tracks", "library.tracks");
        assert_eq!(ru(21), "Трек");
        assert_eq!(ru(22), "Трека");
        assert_eq!(ru(25), "Треков");
        assert_eq!(count_in(Locale::English, 1, "library.tracks", "library.tracks"), "Tracks");
        assert_eq!(count_in(Locale::Russian, 1463, "home.stat_artists", "home.stat_artists"), "исполнителя");
    }

    #[test]
    fn other_languages_keep_the_singular_for_one_only() {
        install();
        let en = |n| count_in(Locale::English, n, "home.track_one", "home.tracks_n");
        assert_eq!(en(1), "1 track");
        assert_eq!(en(21), "21 tracks");
        assert_eq!(en(0), "0 tracks");
        assert_eq!(count_in(Locale::French, 0, "library_head.tracks_one", "library_head.tracks_n"), "titres");
        assert_eq!(count_in(Locale::French, 1, "library_head.tracks_one", "library_head.tracks_n"), "titre");
        assert_eq!(count_in(Locale::German, 2, "workshop.file_one", "workshop.file_many"), "Dateien");
    }

    /// Les `_one` russes qui écrivent `{n}` (« {n} библиотека ») le reçoivent.
    #[test]
    fn russian_one_keys_get_their_number() {
        install();
        let ru = |n, one, other| count_in(Locale::Russian, n, one, other);
        assert_eq!(ru(1, "sources.library_one", "sources.libraries_n"), "1 библиотека");
        assert_eq!(ru(1, "servers.proxy_count_one", "servers.proxy_count"), "1 заголовок");
        assert_eq!(ru(21, "mini.next_one", "mini.next_count"), "Далее · 21 трек");
        assert_eq!(ru(3, "mini.past_one", "mini.past_count"), "Ранее · треков: 3");
        assert_eq!(ru(1, "track_view.played_once", "track_view.played_n"), "Прослушан 1 раз");
        assert_eq!(ru(3, "track_view.played_once", "track_view.played_n"), "Прослушан 3 раза");
        assert!(ru(1, "genre_split.summary_one", "genre_split.summary").contains("1 тег"));
    }

    /// Aucune forme russe ne laisse `{n}` en place, quel que soit le nombre.
    #[test]
    fn no_russian_form_keeps_a_raw_placeholder() {
        install();
        let catalog = intl::catalog().unwrap();
        let text = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/ui/translations/ru.json"));
        let root: serde_json::Value = serde_json::from_str(text).unwrap();
        let mut checked = 0;
        for (section, keys) in root.as_object().unwrap() {
            for key in keys.as_object().unwrap().keys().filter(|k| k.ends_with("_one")) {
                let base = key.trim_end_matches("_one");
                let Some(other) = [format!("{base}_n"), format!("{base}s_n"), format!("{base}_many"), format!("{base}_other")]
                    .into_iter()
                    .map(|k| format!("{section}.{k}"))
                    .find(|k| catalog.get(Locale::Russian, k).is_some())
                else {
                    continue;
                };
                for n in [1, 2, 5, 11, 21, 22, 25, 101] {
                    let shown = count_in(Locale::Russian, n, &format!("{section}.{key}"), &other);
                    assert!(!shown.contains("{n}"), "{section}.{key} ({n}) : {shown}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 400);
    }

    #[test]
    fn stars_read_as_words() {
        install();
        assert_eq!(count_in(Locale::Russian, 2, "actions.stars_one", "actions.stars_n"), "2 звезды");
        assert_eq!(count_in(Locale::English, 1, "actions.stars_one", "actions.stars_n"), "1 star");
    }
}
