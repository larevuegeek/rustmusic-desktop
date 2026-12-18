use chrono::Datelike;

use super::string::{normalize_year, plausible_year};

#[test]
fn years_beyond_next_year_are_refused() {
    let next = (chrono::Local::now().year() + 1).to_string();
    let later = (chrono::Local::now().year() + 2).to_string();
    assert!(plausible_year("1983") && plausible_year(&next));
    assert!(!plausible_year("2802") && !plausible_year(&later) && !plausible_year("abcd"));
    assert_eq!(normalize_year(Some("1983-02-28".into())).as_deref(), Some("1983"));
    assert_eq!(normalize_year(Some("2802".into())), None);
    assert_eq!(normalize_year(Some("23/08/2019".into())).as_deref(), Some("2019"));
    assert_eq!(normalize_year(Some("23/08/19".into())), None);
}
