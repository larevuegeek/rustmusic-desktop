use crate::models::layout::*;
use std::time::Duration;
use crate::app::music_app::MusicApp;
use crate::helper::error::app_error::AppError;

/// Durée d'un avis d'erreur qui porte un détail technique, plus long à lire.
const ERROR_DETAIL_MS: u64 = 6000;

impl MusicApp {
    /// `toasts.push` : affiché, puis retiré après `duration` (2,5 s par défaut).
    pub(crate) fn toast(&mut self, kind: ToastKind, title: impl Into<String>, message: Option<String>) {
        self.toast_for(kind, title, message, 2500);
    }

    /// Un avis qui reste `ms` millisecondes : un message long se lit moins vite.
    pub(crate) fn toast_for(&mut self, kind: ToastKind, title: impl Into<String>, message: Option<String>, ms: u64) {
        self.toast_push(Toast { id: 0, kind, title: title.into(), message, detail: None }, ms);
    }

    /// Une erreur : son message traduit, et le texte technique en détail (aussi au journal).
    pub(crate) fn toast_error(&mut self, title: impl Into<String>, error: impl Into<AppError>) {
        let error = error.into();
        let title = title.into();
        log::warn!("⚠️  {title} : {error}");
        let detail = error.detail();
        let ms = if detail.is_some() { ERROR_DETAIL_MS } else { 2500 };
        self.toast_push(Toast { id: 0, kind: ToastKind::Error, title, message: Some(error.message()), detail }, ms);
    }

    fn toast_push(&mut self, toast: Toast, ms: u64) {
        let t = &mut self.views.toasts;
        let id = t.next;
        t.next += 1;
        t.list.push(Toast { id, ..toast });
        self.backend.call(async move { tokio::time::sleep(Duration::from_millis(ms)).await }, move |me, ()| me.toast_remove(id));
    }

    pub(crate) fn toast_remove(&mut self, id: u64) -> bool {
        let before = self.views.toasts.list.len();
        self.views.toasts.list.retain(|t| t.id != id);
        before != self.views.toasts.list.len()
    }
}
