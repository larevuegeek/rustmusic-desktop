use super::*;

#[test]
fn layout_round_trips_through_the_setting() {
    let mut l = PrintLayout { size: PrintSize::Karaoke, centered: true, columns: 2, ..Default::default() };
    l.toggle(PrintPart::Album);
    l.toggle(PrintPart::Cover);
    assert_eq!(l.encode(), "size=karaoke;align=center;columns=2;hide=album,cover");
    assert_eq!(PrintLayout::parse(&l.encode()), l);
}

#[test]
fn unknown_or_empty_setting_gives_the_default() {
    assert_eq!(PrintLayout::parse(""), PrintLayout::default());
    assert_eq!(PrintLayout::parse("size=huge;columns=9;foo=bar"), PrintLayout::default());
}

#[test]
fn album_line_joins_album_and_year() {
    assert_eq!(album_line(Some("Abbey Road"), Some("1969-09-26")).as_deref(), Some("Abbey Road (1969)"));
    assert_eq!(album_line(Some(" "), Some("2001")).as_deref(), Some("2001"));
    assert_eq!(album_line(None, None), None);
}

fn lyric(text: &str, tr: &[&str]) -> LyricLine {
    LyricLine { text: text.into(), translation: tr.iter().map(|x| x.to_string()).collect(), ..Default::default() }
}

#[test]
fn print_lines_prefer_plain_text_unless_translated() {
    let mut l = LyricsState { plain: Some("A\n\nB".into()), lines: vec![lyric("a", &[]), lyric("b", &[])], ..Default::default() };
    assert_eq!(print_lines(&l).len(), 3);
    l.lines[0].translation = vec!["x".into()];
    assert_eq!(print_lines(&l)[0], ("a".to_string(), vec!["x".to_string()]));
    l.plain = None;
    l.lines[0].translation.clear();
    assert_eq!(print_lines(&l).len(), 2);
}

#[test]
fn preview_splits_two_columns_between_stanzas() {
    let lines: Vec<PrintLine> = ["1", "2", "", "3", "4", "", "5", "6"].iter().map(|x| (x.to_string(), Vec::new())).collect();
    let mut s = LyricsPrintState { lines, ..Default::default() };
    assert_eq!(s.preview_columns().len(), 1);
    s.layout.columns = 2;
    let cols = s.preview_columns();
    assert_eq!(cols.len(), 2);
    let texts = |c: &Vec<PreviewRow>| c.iter().map(|r| r.text.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&cols[0]), ["1", "2", "", "3", "4"]);
    assert_eq!(texts(&cols[1]), ["5", "6"]);
}
