use crate::models::tags::{WorkshopFile, WorkshopPage};

fn file(i: usize) -> WorkshopFile {
    WorkshopFile {
        path: format!("C:/musique/{i:05}.flac"),
        original: Default::default(),
        edits: Default::default(),
        readable: true,
        cover: None,
        pending_cover: None,
    }
}

#[test]
fn a_whole_library_builds_only_a_slice_of_the_workshop() {
    let mut page = WorkshopPage { files: (0..14_231).map(file).collect(), ..Default::default() };
    assert_eq!(page.window_lines().len(), page.window.initial);
    assert_eq!(page.window_lines()[0].path, "C:/musique/00000.flac");
    // La grille demande les lignes autour de la vue : seules celles-ci sont bâties.
    page.window.requested(10_000..10_150, false);
    let later = page.window_lines();
    assert_eq!(later.len(), 150);
    assert_eq!(later[0].path, "C:/musique/10000.flac");
}

fn fix_file(path: &str, title: &str, artist: &str) -> crate::models::tags::FixFile {
    let mut tags: [String; 12] = Default::default();
    tags[1] = title.into();
    tags[2] = artist.into();
    crate::models::tags::FixFile { path: path.into(), tags, readable: true, title: "Proposé".into(), track: "4".into(), on: true, ..Default::default() }
}

#[test]
fn the_folder_only_fills_what_is_empty() {
    use crate::models::tags::FixState;
    let s = FixState {
        values: ["Riot Van".into(), "Arctic Monkeys".into(), "Whatever".into(), "2006".into(), "6".into()],
        files: vec![fix_file("a.mp3", "", ""), fix_file("b.mp3", "Mardy Bum", "Arctic Monkeys"), fix_file("c.mp3", "", "")],
        siblings: true,
        ..Default::default()
    };
    let items = super::fix_items(&s);
    let edit = |i: usize| items[i]["edit"].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(items.len(), 3);
    assert_eq!(edit(0), ["album", "artist", "title", "track_number", "year"]);
    // Titre et artiste déjà là : seuls l'album, l'année et le numéro s'ajoutent.
    assert_eq!(edit(1), ["album", "track_number", "year"]);
    assert_eq!(items[2]["edit"]["title"], "Proposé");
    // Sans les voisins, le morceau seul.
    assert_eq!(super::fix_items(&FixState { siblings: false, ..s }).len(), 1);
}

#[test]
fn the_path_is_coloured_where_a_value_appears() {
    let p = super::pieces("Arctic Monkeys - 2006 - Whatever", &[("arctic monkeys".into(), "artist"), ("Whatever".into(), "album"), ("2006".into(), "year")]);
    let got: Vec<(&str, &str)> = p.iter().map(|x| (x.text.as_str(), x.kind)).collect();
    assert_eq!(got, [("Arctic Monkeys", "artist"), (" - ", ""), ("2006", "year"), (" - ", ""), ("Whatever", "album")]);
}

#[test]
fn typing_counts_before_enter() {
    let mut page = WorkshopPage { files: (0..3).map(file).collect(), ..Default::default() };
    page.editing = Some((page.files[0].path.clone(), 1));
    page.draft = "  ".into();
    assert!(page.typing().is_empty(), "une case ouverte sans saisie ne compte pas");
    page.draft = "Riot  Van".into();
    assert_eq!(page.typing().len(), 1);
    // Panneau : la valeur tapée vaut pour toute la sélection.
    page.selected = page.files.iter().map(|f| f.path.clone()).collect();
    page.drafts.insert(2, "Arctic Monkeys".into());
    assert_eq!(page.typing().len(), 3);
}

/// Chaque action des menus Tags et Fichiers de l'Atelier mène quelque part (#124).
#[test]
fn every_workshop_menu_action_is_wired() {
    use crate::models::{app::Msg, tags::TagsMsg};
    let template = include_str!("../../../ui/templates/tags/TagWorkshopToolbar.ui");
    // Entrées (icône, titre, description, état) : le titre désigne l'action.
    let entry = regex::Regex::new(r#"\("[^"]+", "([a-z_]+\.[a-z_]+)", "[a-z_.]+", \du8\)"#).unwrap();
    let keys: Vec<&str> = entry.captures_iter(template).map(|c| c.get(1).unwrap().as_str()).collect();
    assert_eq!(keys.len(), 6, "{keys:?}");
    assert!(keys.contains(&"workshop.cover_action"), "{keys:?}");
    for key in keys {
        assert!(!matches!(super::tag_workshop::workshop_action(key), Msg::Tags(TagsMsg::Menu(None))), "{key}");
    }
}
