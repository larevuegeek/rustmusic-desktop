use crate::app::music_app::MusicApp;
use crate::commands::library::audit_command::{AuditAlbum, AuditGroupView, AuditReport};
use crate::controller::shared::section_windows::tests::{open, run};
use crate::models::albums::ViewMode;
use crate::models::app::Route;
use crate::models::tags::*;

fn file(path: &str, title: &str) -> WorkshopFile {
    let mut original: [String; 12] = Default::default();
    original[1] = title.into();
    WorkshopFile { path: path.into(), original, edits: Default::default(), readable: true, cover: None, pending_cover: None }
}

fn page(id: u64, lot: WorkshopLot, files: Vec<WorkshopFile>) -> WorkshopPage {
    let selected = files.iter().map(|f| f.path.clone()).collect();
    WorkshopPage { id, lot, files, selected, shown: vec![0, 1, 2], ..Default::default() }
}

fn report() -> AuditReport {
    let group = |kind: &str, severity: &str, paths: &[&str]| AuditGroupView {
        kind: kind.into(),
        severity: severity.into(),
        count: paths.len(),
        paths: paths.iter().map(|p| p.to_string()).collect(),
        samples: Vec::new(),
    };
    AuditReport {
        scanned: 10,
        groups: vec![group("missing_title", "essential", &["/m/b.flac", "/m/c.flac"]), group("missing_year", "incomplete", &["/m/d.flac"])],
        albums: vec![AuditAlbum { id: "al1".into(), title: "In Utero".into(), artist: "Nirvana".into(), cover: None, count: 3, kind: "missing_year".into(), severity: "incomplete".into() }],
    }
}

/// L'atelier ouvert sur la sélection (un fichier modifié), la catégorie « sans titre » en attente.
fn workshop(m: &mut MusicApp) {
    let mut a = file("/m/a.flac", "A");
    a.apply(1, "A bis".into());
    let mut b = file("/m/b.flac", "");
    b.apply(1, "B".into());
    m.views.tags = Some(page(1, WorkshopLot::Basket, vec![a]));
    m.views.workshop.category = Some(page(2, WorkshopLot::Category("missing_title".into()), vec![b, file("/m/c.flac", "")]));
    m.views.workshop.next_id = 2;
    m.views.tag_audit.report = Some(report());
    m.views.tag_audit.concerned = 3;
}

fn edit(p: &WorkshopPage, path: &str) -> Option<String> {
    p.files.iter().find(|f| f.path == path).and_then(|f| f.edits[1].clone())
}

/// L'atelier ouvert, puis `check` sur l'application.
fn with_workshop(fill: impl FnOnce(&mut MusicApp), check: impl FnOnce(&mut MusicApp)) {
    let mut app = open(ViewMode::Grid, Route::Tags(None), fill);
    app.update_app(check).unwrap();
}

#[test]
fn switching_between_the_selection_and_a_category_keeps_their_changes() {
    run(|| {
        with_workshop(workshop, |m| {
            m.tags_update(TagsMsg::AuditPick(0));
            let shown = m.views.tags.as_ref().unwrap();
            assert_eq!(shown.id, 2);
            assert_eq!(edit(shown, "/m/b.flac").as_deref(), Some("B"));
            assert_eq!(edit(m.views.workshop.basket.as_ref().unwrap(), "/m/a.flac").as_deref(), Some("A bis"));
            m.tags_update(TagsMsg::Basket);
            let shown = m.views.tags.as_ref().unwrap();
            assert_eq!((shown.id, edit(shown, "/m/a.flac").as_deref()), (1, Some("A bis")));
            assert_eq!(edit(m.views.workshop.category.as_ref().unwrap(), "/m/b.flac").as_deref(), Some("B"));
        });
    });
}

#[test]
fn another_category_waits_for_the_changes_of_the_open_one_to_be_dropped() {
    run(|| {
        with_workshop(workshop, |m| {
            m.tags_update(TagsMsg::AuditPick(1));
            // La catégorie modifiée s'affiche, avec la question.
            let shown = m.views.tags.as_ref().unwrap();
            assert_eq!((shown.id, shown.confirm_leave), (2, true));
            assert_eq!(m.views.workshop.pending, Some(WorkshopPending::Category(1)));
            m.tags_update(TagsMsg::KeepEditing);
            assert_eq!(m.views.workshop.pending, None);
            assert_eq!(edit(m.views.tags.as_ref().unwrap(), "/m/b.flac").as_deref(), Some("B"));
            m.tags_update(TagsMsg::AuditPick(1));
            m.tags_update(TagsMsg::Leave);
            let shown = m.views.tags.as_ref().unwrap();
            assert_eq!(shown.lot, WorkshopLot::Category("missing_year".into()));
            assert!(shown.loading);
            // La sélection n'a rien perdu.
            assert_eq!(edit(m.views.workshop.basket.as_ref().unwrap(), "/m/a.flac").as_deref(), Some("A bis"));
        });
    });
}

#[test]
fn clearing_a_modified_selection_asks_first() {
    run(|| {
        with_workshop(workshop, |m| {
            m.tags_update(TagsMsg::Clear);
            assert!(m.views.tags.as_ref().unwrap().confirm_leave);
            assert_eq!(m.views.tags.as_ref().unwrap().files.len(), 1);
            m.tags_update(TagsMsg::Leave);
            let shown = m.views.tags.as_ref().unwrap();
            assert_eq!((shown.lot.clone(), shown.files.len(), shown.confirm_leave), (WorkshopLot::Basket, 0, false));
            // Sans modification : vidée sans question.
            m.views.tags.as_mut().unwrap().files.push(file("/m/e.flac", "E"));
            m.tags_update(TagsMsg::Clear);
            assert!(m.views.tags.as_ref().unwrap().files.is_empty());
        });
    });
}

#[test]
fn the_checked_files_of_a_category_join_the_selection_once_without_their_changes() {
    run(|| {
        with_workshop(workshop, |m| {
            m.tags_update(TagsMsg::AuditPick(0));
            m.tags_update(TagsMsg::AddToBasket);
            m.tags_update(TagsMsg::AddToBasket);
            let basket = m.views.workshop.basket.as_ref().unwrap();
            let paths: Vec<&str> = basket.files.iter().map(|f| f.path.as_str()).collect();
            assert_eq!(paths, ["/m/a.flac", "/m/b.flac", "/m/c.flac"]);
            assert_eq!(edit(basket, "/m/b.flac"), None);
            assert!(basket.selected.contains("/m/c.flac"));
            assert_eq!(m.workshop_badge().as_deref(), Some("3"));
        });
    });
}

#[test]
fn the_empty_selection_shows_the_albums_to_review_and_the_folded_rail_its_counts() {
    run(|| {
        let app = open(ViewMode::Grid, Route::Tags(None), |m| {
            workshop(m);
            m.views.tags = Some(page(1, WorkshopLot::Basket, Vec::new()));
            m.data.settings.insert("workshop_rail".into(), "folded".into());
        });
        let texts = app.texts();
        assert!(texts.iter().any(|t| *t == "In Utero"), "{texts:?}");
        assert!(texts.iter().any(|t| *t == "70%"), "{texts:?}");
        let rv = app.app().rail_view();
        assert!(rv.folded);
        assert_eq!(rv.sections.iter().map(|s| s.short.as_str()).collect::<Vec<_>>(), ["2", "1"]);
    });
}
