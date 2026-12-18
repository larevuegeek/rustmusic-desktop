use std::path::Path;

use super::xspf::*;

fn list(root: &str, tracks: &str) -> String {
    format!("\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\"{root}><trackList>{tracks}</trackList></playlist>")
}

fn track(location: &str) -> String {
    format!("<track><location>{location}</location></track>")
}

fn paths(text: &str, base: &str) -> Vec<String> {
    parse(text, Path::new(base)).paths.iter().map(|p| p.to_string_lossy().replace('\\', "/")).collect()
}

/// Écrit comme VLC 3 : l'arbre de l'extension suit l'ordre de la liste.
const VLC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<playlist xmlns="http://xspf.org/ns/0/" xmlns:vlc="http://www.videolan.org/vlc/playlist/ns/0/" version="1">
	<title>Playlist</title>
	<trackList>
		<track>
			<location>file:///C:/Musique/Silent%20Sphere/02%20-%20Rock%20&amp;%20Roll%20%C3%A9t%C3%A9.flac</location>
			<title>Rock &amp; Roll</title>
			<creator>Silent Sphere</creator>
			<image>file:///C:/cover.jpg</image>
			<duration>201600</duration>
			<extension application="http://www.videolan.org/vlc/playlist/0">
				<vlc:id>0</vlc:id>
				<vlc:option>start-time=12</vlc:option>
			</extension>
		</track>
		<track>
			<location>file:///C:/Musique/Silent%20Sphere/01.mp3</location>
			<extension application="http://www.videolan.org/vlc/playlist/0">
				<vlc:id>1</vlc:id>
			</extension>
		</track>
	</trackList>
	<extension application="http://www.videolan.org/vlc/playlist/0">
		<vlc:item tid="0"/>
		<vlc:item tid="1"/>
	</extension>
</playlist>
"#;

#[test]
fn a_vlc_list_keeps_its_order_and_gives_no_name() {
    let got = parse(VLC, Path::new("D:/Listes"));
    assert_eq!(got.title, None, "« Playlist » pour toutes");
    assert_eq!(paths(VLC, "D:/Listes"), ["C:/Musique/Silent Sphere/02 - Rock & Roll été.flac", "C:/Musique/Silent Sphere/01.mp3"]);
}

#[test]
fn reads_every_kind_of_location() {
    let cases = [
        ("file:///home/d/a%20b.flac", "/home/d/a b.flac"),
        ("file://localhost/home/d/a.flac", "/home/d/a.flac"),
        ("file:/home/d/a.flac", "/home/d/a.flac"),
        ("file://nas/music/Queen/01.flac", "//nas/music/Queen/01.flac"),
        ("file:////nas/music/Queen/01.flac", "//nas/music/Queen/01.flac"),
        ("<![CDATA[file:///m/a & b.flac]]>", "/m/a & b.flac"),
        ("\n  file:///m/&#233;t&#xE9;.flac\n", "/m/été.flac"),
        ("file:///m/100% pur.flac", "/m/100% pur.flac"),
        (r"C:\Musique\a%20b.flac", "C:/Musique/a%20b.flac"),
    ];
    for (location, expected) in cases {
        assert_eq!(paths(&list("", &track(location)), "/listes"), [expected], "{location}");
    }
}

#[test]
fn relative_locations_start_from_the_list_or_from_xml_base() {
    let one = track("Queen/a%20b.flac");
    assert_eq!(paths(&list("", &one), "/listes"), ["/listes/Queen/a b.flac"]);
    assert_eq!(paths(&list(" xml:base=\"file:///m/Albums/liste.xspf\"", &one), "/listes"), ["/m/Albums/Queen/a b.flac"]);
    assert_eq!(paths(&list(" xml:base=\"Albums/\"", &one), "/listes"), ["/listes/Albums/Queen/a b.flac"]);
    // Base web : seules les adresses complètes du disque restent.
    let both = format!("{one}{}", track("file:///m/c.flac"));
    assert_eq!(paths(&list(" xml:base=\"https://x.example/music/\"", &both), "/listes"), ["/m/c.flac"]);
}

#[test]
fn web_addresses_are_left_out_and_the_first_readable_location_wins() {
    let tracks = format!(
        "{}<track><location>https://x.example/a.flac</location><location>file:///m/a.flac</location><location>file:///m/b.flac</location></track>{}{}",
        track("http://radio.example/live.mp3"), track("vlc://nop"), track("")
    );
    assert_eq!(paths(&list("", &tracks), "/l"), ["/m/a.flac"]);
}

#[test]
fn the_list_title_is_never_the_one_of_a_track() {
    let tracks = "<track><title>Morceau</title><location>file:///m/a.flac</location></track>";
    assert_eq!(parse(&list("", tracks), Path::new("/l")).title, None);
    let named = list("", tracks).replace("<trackList>", "<title> Été  &amp; soleil </title><trackList>");
    assert_eq!(parse(&named, Path::new("/l")).title.as_deref(), Some("Été & soleil"));
    let after = list("", tracks).replace("</trackList>", "</trackList><title>Après</title>");
    assert_eq!(parse(&after, Path::new("/l")).title.as_deref(), Some("Après"));
}

#[test]
fn a_damaged_file_never_panics() {
    // Coupée au milieu du deuxième morceau : le premier reste.
    let cut = &VLC[..VLC.find("01.mp3").unwrap()];
    assert_eq!(paths(cut, "/l").len(), 1);
    let named = list("", &track("file:///m/a.flac")).replace("</trackList></playlist>", "<track><title>Coupé</title>");
    assert_eq!(parse(&named, Path::new("/l")).title, None);
    for (end, _) in VLC.char_indices() {
        parse(&VLC[..end], Path::new("/l"));
    }
    for text in ["", "<", "<playlist", "<playlist xml:base=", "<html><body>Erreur 404</body></html>", "</track><track></track>"] {
        assert_eq!(parse(text, Path::new("/l")), Xspf::default(), "{text}");
    }
}

#[test]
fn the_format_is_told_by_the_content() {
    assert!(is_xspf(VLC) && is_xspf("\u{feff}\n <playlist/>"));
    assert!(!is_xspf("#EXTM3U\nC:\\a.flac") && !is_xspf("\u{feff}a.flac") && !is_xspf(""));
}
