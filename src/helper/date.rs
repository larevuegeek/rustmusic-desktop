//! Dates de la base : lecture des textes SQLite ou ISO 8601, et temps écoulé, que
//! `karbon_ui::intl` met en mots dans la langue de l'utilisateur.

use chrono::{DateTime, Utc};
use karbon_ui::intl::{t, t_with};

use crate::app::resources::translations::current_language;

/// Une date SQLite (sans fuseau, en UTC) ou ISO 8601, en instant.
pub fn parse_date(text: &str) -> Option<DateTime<Utc>> {
    let iso = if text.contains('T') {
        text.to_string()
    } else {
        format!("{}Z", text.replacen(' ', "T", 1))
    };
    DateTime::parse_from_rfc3339(&iso)
        .map(|d| d.with_timezone(&Utc))
        .ok()
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
                .ok()
                .map(|d| d.and_utc())
        })
}

/// L'année à quatre chiffres d'une date libre (tag `date`), sinon vide.
pub fn date_to_year(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        let run = bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
        if run == 4 {
            let year: u32 = text[i..i + 4].parse().unwrap_or(0);
            if (1000..=2999).contains(&year) {
                return year.to_string();
            }
        }
        i += run.max(1);
    }
    String::new()
}

/// Secondes écoulées entre la date `text` et `now` (`intl::relative_time`), ou `None`
/// si le texte n'est pas une date.
pub fn elapsed_seconds(text: &str, now: DateTime<Utc>) -> Option<i64> {
    parse_date(text).map(|instant| (now - instant).num_seconds())
}

/// Temps relatif long dans la langue courante : « 3 分钟前 », « yesterday ».
///
/// `karbon_ui::intl` n'a pas de locale chinoise (`Locale::parse("zh")` → English) :
/// en chinois on produit le texte ici, sinon on délègue à la bibliothèque.
pub fn relative_time(elapsed_seconds: i64) -> String {
    if current_language() == "zh" {
        relative_time_zh(elapsed_seconds)
    } else {
        karbon_ui::intl::relative_time(elapsed_seconds)
    }
}

/// Temps relatif court pour les emplacements serrés : « 刚刚 », « 3 min ago ».
pub fn relative_time_short(elapsed_seconds: i64) -> String {
    if current_language() == "zh" {
        relative_time_short_zh(elapsed_seconds)
    } else {
        karbon_ui::intl::relative_time_short(elapsed_seconds)
    }
}

/// « 刚刚 », « 3 分钟前 », « 昨天 », « 5 个月前 », « 2 年前 ».
fn relative_time_zh(elapsed_seconds: i64) -> String {
    let s = elapsed_seconds.unsigned_abs();
    if s < 60 {
        return "刚刚".into();
    }
    let (n, unit) = if s < 3_600 {
        (s / 60, "分钟前")
    } else if s < 86_400 {
        (s / 3_600, "小时前")
    } else if s < 86_400 * 30 {
        if s / 86_400 == 1 {
            return "昨天".into();
        }
        (s / 86_400, "天前")
    } else if s < 86_400 * 365 {
        (s / (86_400 * 30), "个月前")
    } else {
        (s / (86_400 * 365), "年前")
    };
    format!("{n} {unit}")
}

/// « 刚刚 », « 3 分钟前 », « 2 小时前 », « 4 天前 ».
fn relative_time_short_zh(elapsed_seconds: i64) -> String {
    let s = elapsed_seconds.unsigned_abs();
    if s < 60 {
        return "刚刚".into();
    }
    let (n, unit) = if s < 3_600 {
        (s / 60, "分钟前")
    } else if s < 86_400 {
        (s / 3_600, "小时前")
    } else {
        (s / 86_400, "天前")
    };
    format!("{n} {unit}")
}

/// Durée en mots dans la langue courante : « 208 天 10 小时 », « 45 min ».
///
/// `karbon_ui::intl` n'a pas de locale chinoise : ses unités restent `d` / `h` / `min`,
/// d'où le texte chinois produit ici.
pub fn format_duration(seconds: f64) -> String {
    if current_language() == "zh" {
        duration_zh(seconds)
    } else {
        karbon_ui::intl::duration(seconds)
    }
}

/// « 208 天 10 小时 », « 3 小时 05 分钟 », « 45 分钟 ».
fn duration_zh(seconds: f64) -> String {
    let minutes = (seconds.max(0.) / 60.).round() as u64;
    let (d, h, m) = (minutes / 1440, (minutes % 1440) / 60, minutes % 60);
    if d > 0 {
        format!("{d} 天 {h} 小时")
    } else if h > 0 {
        format!("{h} 小时 {m:02} 分钟")
    } else {
        format!("{m} 分钟")
    }
}

/// Date et heure locales dans la langue courante : « 2026年12月1日 16:05 »,
/// « Nov 7, 2026, 4:20 AM ».
pub fn date_time(time: std::time::SystemTime) -> String {
    if current_language() == "zh" {
        let d = karbon_ui::intl::DateTime::local(time);
        format!("{}年{}月{}日 {:02}:{:02}", d.year, d.month, d.day, d.hour, d.minute)
    } else {
        karbon_ui::intl::date_time(time)
    }
}

/// Nom du mois (1 à 12) dans la langue de l'utilisateur : « mars », « March ».
pub fn month_name(month: u32) -> String {
    t(&format!("dates.month_{month}"))
}

/// Nom court du mois : « févr. », « Feb ».
pub fn month_short(month: u32) -> String {
    t(&format!("dates.month_short_{month}"))
}

/// « 12 mars 1994 », « March 12, 1994 ».
pub fn long_date(day: u32, month: u32, year: i32) -> String {
    t_with("dates.long", &[("d", &day.to_string()), ("month", &month_name(month)), ("y", &year.to_string())])
}

/// « 12 mars », « Mar 12 » (mois court).
pub fn day_month(day: u32, month: u32) -> String {
    t_with("dates.day_month", &[("d", &day.to_string()), ("month", &month_short(month))])
}

/// « 12 mars 2024 », « Mar 12, 2024 » (mois court).
pub fn day_month_year(day: u32, month: u32, year: i32) -> String {
    t_with("dates.day_month_year", &[("d", &day.to_string()), ("month", &month_short(month)), ("y", &year.to_string())])
}

/// « mars 2024 », « March 2024 ».
pub fn month_year(month: u32, year: i32) -> String {
    t_with("dates.month_year", &[("month", &month_name(month)), ("y", &year.to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_dates_are_read_as_utc() {
        let now = parse_date("2026-11-06 20:00:00").unwrap();
        assert_eq!(elapsed_seconds("2026-11-06 19:57:00", now), Some(180));
        assert_eq!(elapsed_seconds("2026-11-02T20:00:00Z", now), Some(4 * 86_400));
        assert_eq!(elapsed_seconds("jamais", now), None);
    }

    #[test]
    fn chinese_relative_time_boundaries() {
        assert_eq!(relative_time_zh(0), "刚刚");
        assert_eq!(relative_time_zh(59), "刚刚");
        assert_eq!(relative_time_zh(60), "1 分钟前");
        assert_eq!(relative_time_zh(3_600), "1 小时前");
        assert_eq!(relative_time_zh(86_400), "昨天");
        assert_eq!(relative_time_zh(2 * 86_400), "2 天前");
        assert_eq!(relative_time_zh(40 * 86_400), "1 个月前");
        assert_eq!(relative_time_zh(400 * 86_400), "1 年前");
        assert_eq!(relative_time_short_zh(90), "1 分钟前");
        assert_eq!(relative_time_short_zh(86_400), "1 天前");
        assert_eq!(relative_time_short_zh(-120), "2 分钟前");
    }

    #[test]
    fn chinese_durations_use_chinese_units() {
        assert_eq!(duration_zh(0.), "0 分钟");
        assert_eq!(duration_zh(90.), "2 分钟");
        assert_eq!(duration_zh(45. * 60.), "45 分钟");
        assert_eq!(duration_zh(3. * 3600. + 5. * 60.), "3 小时 05 分钟");
        assert_eq!(duration_zh(208. * 86_400. + 10. * 3600.), "208 天 10 小时");
    }
}
