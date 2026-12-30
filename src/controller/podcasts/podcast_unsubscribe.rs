use crate::app::music_app::MusicApp;
use crate::commands::online::podcast_command;
use crate::models::app::Msg;
use crate::models::app::Route;
use crate::models::layout::Popin;
use crate::models::podcasts::PodcastsMsg;
use karbon_ui::intl::t;

impl MusicApp {
    /// La confirmation avant de se désabonner : l'écoute de l'émission est oubliée.
    pub(crate) fn ask_unsubscribe(&mut self, id: i64) -> bool {
        let Some(title) = self.data.podcasts.iter().find(|p| p.id == id).map(|p| p.title.clone()) else { return false };
        self.open_popin(Popin::confirm(
            title,
            t("podcasts.unsubscribe_confirm"),
            t("podcasts.unsubscribe"),
            t("common.cancel"),
            true,
            Msg::Podcasts(PodcastsMsg::Unsubscribe(id)),
        ));
        true
    }

    pub(crate) fn podcast_unsubscribe(&mut self, id: i64) {
        let app = self.backend.app.clone();
        let profile = self.data.profile_id().unwrap_or(0);
        self.backend.call(
            async move {
                podcast_command::podcast_unsubscribe(app.state(), id).await?;
                podcast_command::get_podcasts(app.state(), profile).await
            },
            move |me, r| {
                match r {
                    Ok(all) => {
                        me.data.podcasts = all;
                        me.podcasts_latest();
                        // Sa page n'a plus rien à montrer.
                        if *me.route() == Route::Podcast(id) {
                            me.views.show = None;
                            return me.handle(Msg::Go(Route::Podcasts));
                        }
                    }
                    Err(e) => me.toast_error(t("notify.error"), e),
                }
                true
            },
        );
    }
}

#[cfg(test)]
mod tests;
