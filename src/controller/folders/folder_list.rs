//! L'explorateur de dossiers : chargement des données et réponse aux messages.

use crate::models::folders::*;
use crate::app::music_app::MusicApp;
use crate::commands::library::library_command;
use crate::controller::library::collection_menu::count;
use crate::models::layout::ToastKind;
use karbon_ui::intl::t;

impl MusicApp {
    pub(crate) fn folders_open(&mut self) {
        // Sans bibliothèque, rien de l'ancienne ne reste affiché.
        let Some(library) = self.data.library_id else {
            self.views.folders = None;
            return;
        };
        let is_remote = self.data.library().is_some_and(|l| l.server_id.is_some());
        if !self.views.folders.as_ref().is_some_and(|p| p.library_id == library) {
            self.views.folders = Some(FoldersPage { library_id: library, sort: "name", is_remote, loading: is_remote, ..Default::default() });
        }
        if is_remote {
            self.folders_load_remote(library);
        }
        self.load_library_dirs();
    }

    /// Bibliothèque d'un serveur : l'arbre de ses chemins, relu à chaque ouverture (synchro faite entre-temps).
    fn folders_load_remote(&mut self, library: i64) {
        let app = self.backend.app.clone();
        self.backend.call(async move { library_command::load_remote_tree(app.state(), library).await }, move |me, tree| {
            let Some(page) = me.views.folders.as_mut().filter(|p| p.library_id == library) else { return false };
            match tree {
                Ok(tree) => page.remote = Some(std::sync::Arc::new(tree)),
                Err(e) => log::warn!("[dossiers] arbre du serveur : {e}"),
            }
            page.loading = false;
            let dir = page.path.clone().unwrap_or_default();
            page.entries = page.remote.as_ref().map(|t| t.list(&dir)).unwrap_or_default();
            true
        });
    }

    pub(crate) fn folders_navigate(&mut self, path: String, name: String) {
        let Some(library) = self.data.library_id else { return };
        let Some(page) = self.views.folders.as_mut() else { return };
        page.loading = true;
        page.path = Some(path.clone());
        page.search.clear();
        page.window.reset();
        page.files_window.reset();
        // Les rangs cochés désignaient les fichiers du dossier quitté.
        if let Some(s) = self.views.selection.as_mut() {
            s.picked.clear();
            s.all = false;
        }
        match page.breadcrumb.iter().position(|(_, p)| *p == path) {
            Some(i) => page.breadcrumb.truncate(i + 1),
            None => page.breadcrumb.push((name, path.clone())),
        }
        // Serveur : lu dans l'arbre (en attente de lui s'il n'est pas encore là).
        if page.is_remote {
            if let Some(tree) = page.remote.clone() {
                page.entries = tree.list(&path);
                page.loading = false;
            }
            return;
        }
        let app = self.backend.app.clone();
        let p = path.clone();
        self.backend.call(
            async move { library_command::list_directory(app.state(), library, p).await.unwrap_or_default() },
            move |me, entries| {
                let Some(page) = me.views.folders.as_mut().filter(|x| x.path.as_deref() == Some(path.as_str())) else { return false };
                page.entries = entries;
                page.loading = false;
                true
            },
        );
    }

    pub(crate) fn folders_search(&mut self, value: String) -> bool {
        let Some(page) = self.views.folders.as_mut() else { return false };
        page.search = value;
        page.window.reset();
        page.files_window.reset();
        true
    }


    pub(crate) fn folders_update(&mut self, msg: FoldersMsg) -> bool {
        match msg {
            FoldersMsg::Open(path, name) => {
                self.folders_navigate(path, name);
                return true;
            }
            FoldersMsg::Parent => {
                let parent = self.views.folders.as_ref().and_then(|p| (p.breadcrumb.len() > 1).then(|| p.breadcrumb[p.breadcrumb.len() - 2].clone()));
                match parent {
                    Some((name, path)) => self.folders_navigate(path, name),
                    None => return self.folders_update(FoldersMsg::Root),
                }
                return true;
            }
            FoldersMsg::PlayFile(_) | FoldersMsg::PlayFolder if self.views.folders.is_some() => {
                let queue = crate::controller::tracks::track_rows::to_queue(self.data.profile_id().unwrap_or(0), &self.folder_tracks());
                let start = match &msg {
                    FoldersMsg::PlayFile(p) => p.clone(),
                    _ => queue.first().map(|q| q.path.clone()).unwrap_or_default(),
                };
                if !queue.is_empty() {
                    self.play_list(queue, &start);
                }
                return true;
            }
            FoldersMsg::PlayNext | FoldersMsg::Enqueue => {
                let tracks = self.folder_tracks();
                let n = tracks.len();
                if n == 0 {
                    return false;
                }
                if msg == FoldersMsg::PlayNext {
                    let profile = self.data.profile_id().unwrap_or(0);
                    self.queue_insert_next(crate::controller::tracks::track_rows::to_queue(profile, &tracks));
                    self.toast(ToastKind::Success, t("notify.added_next"), Some(count(n, "notify.next_one", "notify.next_n")));
                } else {
                    self.enqueue_views(&tracks);
                    self.toast(ToastKind::Success, t("notify.queued"), Some(count(n, "notify.queued_one", "notify.queued_n")));
                }
                return true;
            }
            FoldersMsg::Pick(i) => {
                let track = self.folder_tracks().get(i).cloned();
                return self.selection_toggle_row(i, track);
            }
            FoldersMsg::EditTags => {
                let paths: Vec<String> = self.folder_tracks().into_iter().map(|t| t.path).collect();
                if paths.is_empty() {
                    return false;
                }
                self.with_writable(paths, karbon_ui::intl::t("workshop.title"), move |me, paths| {
                    me.basket_add(paths);
                    me.basket_open()
                });
            }
            FoldersMsg::Range(range) => {
                let export = self.export;
                let Some(page) = self.views.folders.as_mut() else { return false };
                return page.window.requested(range, export);
            }
            FoldersMsg::FilesRange(range) => {
                let export = self.export;
                let Some(page) = self.views.folders.as_mut() else { return false };
                return page.files_window.requested(range, export);
            }
            _ => {}
        }
        let Some(page) = self.views.folders.as_mut() else { return false };
        match msg {
            FoldersMsg::Root => {
                page.path = None;
                page.breadcrumb.clear();
                // Serveur : la racine de son arbre ; disque : les dossiers importés.
                page.entries = page.remote.as_ref().map(|t| t.list("")).unwrap_or_default();
                page.search.clear();
                page.window.reset();
                page.files_window.reset();
            }
            FoldersMsg::Sort(k) => {
                page.sort = k;
                page.window.reset();
                page.files_window.reset();
                self.menu = None;
            }
            FoldersMsg::Covers => page.without_covers = !page.without_covers,
            _ => {}
        }
        true
    }
}
