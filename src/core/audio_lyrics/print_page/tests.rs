use super::*;

fn line(text: &str, tr: &[&str]) -> PrintLine {
    (text.to_string(), tr.iter().map(|t| t.to_string()).collect())
}

fn sample() -> Vec<PrintLine> {
    vec![
        line("", &[]),
        line("Premier vers", &["First line"]),
        line("Second vers", &[]),
        line("", &[]),
        line("", &[]),
        line("Refrain <fort> & clair", &[]),
        line("", &[]),
    ]
}

#[test]
fn stanzas_split_on_blank_lines() {
    let lines = sample();
    let s = stanzas(&lines);
    assert_eq!(s.len(), 2);
    assert_eq!(s[0].len(), 2);
    assert_eq!(s[1][0].0, "Refrain <fort> & clair");
}

#[test]
fn plain_text_keeps_stanzas_and_optional_translations() {
    let lines = sample();
    assert_eq!(plain_text(&lines, false), "Premier vers\nSecond vers\n\nRefrain <fort> & clair\n");
    assert_eq!(plain_text(&lines, true), "Premier vers\nFirst line\nSecond vers\n\nRefrain <fort> & clair\n");
}

#[test]
fn html_escapes_text_and_honours_options() {
    let lines = sample();
    let page = PrintPage {
        lang: "fr",
        doc_title: "A & B",
        title: Some("Titre \"cité\""),
        artist: None,
        album: Some("Album (2019)"),
        cover: None,
        lines: &lines,
        font_pt: 30,
        centered: true,
        columns: 2,
        translations: false,
    };
    let h = html(&page);
    assert!(h.contains("<title>A &amp; B</title>"));
    assert!(h.contains("<h1>Titre &quot;cité&quot;</h1>"));
    assert!(h.contains("Refrain &lt;fort&gt; &amp; clair"));
    assert!(h.contains("font-size: 30pt"));
    assert!(h.contains("class=\"lyrics cols\""));
    assert!(h.contains("<body class=\"centered\">"));
    assert!(!h.contains("First line"));
    assert!(!h.contains("class=\"artist\""));
    assert!(!h.contains("<img"));
}

#[test]
fn html_without_header_fields_has_no_header() {
    let lines = sample();
    let page = PrintPage {
        lang: "en",
        doc_title: "x",
        title: None,
        artist: None,
        album: None,
        cover: None,
        lines: &lines,
        font_pt: 12,
        centered: false,
        columns: 1,
        translations: true,
    };
    let h = html(&page);
    assert!(!h.contains("<header>"));
    assert!(h.contains("<div class=\"tr\">First line</div>"));
}

#[test]
fn cover_src_passes_urls_through_and_encodes_files() {
    assert_eq!(cover_src("data:image/png;base64,AAA").as_deref(), Some("data:image/png;base64,AAA"));
    assert_eq!(cover_src("https://x/y.jpg").as_deref(), Some("https://x/y.jpg"));
    assert_eq!(cover_src("Z:/absent/cover.jpg"), None);
    let dir = std::env::temp_dir().join(format!("rm-print-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("c.png");
    std::fs::write(&file, [1u8, 2, 3]).unwrap();
    assert_eq!(cover_src(file.to_str().unwrap()).as_deref(), Some("data:image/png;base64,AQID"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn save_unique_never_overwrites() {
    let dir = std::env::temp_dir().join(format!("rm-save-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let a = save_unique(&dir, "Artiste - Titre", "txt", "un").unwrap();
    let b = save_unique(&dir, "Artiste - Titre", "txt", "deux").unwrap();
    assert_eq!(a.file_name().unwrap(), "Artiste - Titre.txt");
    assert_eq!(b.file_name().unwrap(), "Artiste - Titre (2).txt");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "un");
    std::fs::remove_dir_all(&dir).ok();
}
