use crate::models::podcasts::*;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::app::Msg;
use crate::models::app::Route;
use crate::models::podcasts::PodcastsMsg;
use crate::commands::online::podcast_command;

impl MusicApp {
    pub(crate) fn podcast_menu_update(&mut self, msg: PodcastMenuMsg) -> bool {
        match msg {
            PodcastMenuMsg::OpenFollowed(at, id) => {
                let Some(p) = self.data.podcasts.iter().find(|p| p.id == id) else { return false };
                self.menu = None;
                self.views.podcast_menu = Some(PodcastMenu { at, title: p.title.clone(), followed: Some((p.id, p.pinned)), directory: None, episode: None });
            }
            PodcastMenuMsg::OpenDirectory(at, l, i) => {
                let Some(r) = self.directory_at(l, i) else { return false };
                let tracked = self.data.podcasts.iter().find(|p| p.feed_url == r.feed_url).map(|p| (p.id, p.pinned));
                self.menu = None;
                self.views.podcast_menu = Some(PodcastMenu { at, title: r.title, followed: tracked, directory: Some((l, i)), episode: None });
            }
            PodcastMenuMsg::OpenEpisode(at, id) => {
                let Some(e) = self.views.podcasts.latest.iter().find(|e| e.episode.id == id) else { return false };
                let pinned = self.data.podcasts.iter().find(|p| p.id == e.episode.podcast_id).is_some_and(|p| p.pinned);
                let menu = PodcastMenu {
                    at,
                    title: e.episode.title.clone(),
                    followed: Some((e.episode.podcast_id, pinned)),
                    directory: None,
                    episode: Some(id),
                };
                self.menu = None;
                self.views.podcast_menu = Some(menu);
            }
            PodcastMenuMsg::HideFromListen | PodcastMenuMsg::MarkPlayed => {
                let Some(m) = self.views.podcast_menu.take() else { return false };
                let (Some(episode), Some((podcast, _))) = (m.episode, m.followed) else { return true };
                let hide = msg == PodcastMenuMsg::HideFromListen;
                let app = self.backend.app.clone();
                self.backend.call(
                    async move {
                        if hide {
                            podcast_command::podcast_hide_from_listen(app.state(), podcast).await
                        } else {
                            podcast_command::podcast_set_played(app.state(), episode, true).await
                        }
                    },
                    |me, r| {
                        if let Err(e) = r {
                            me.toast_error(t("notify.error"), e);
                        }
                        me.podcasts_latest();
                        true
                    },
                );
            }
            PodcastMenuMsg::Unfollow => {
                let Some((id, _)) = self.views.podcast_menu.take().and_then(|m| m.followed) else { return false };
                return self.ask_unsubscribe(id);
            }
            PodcastMenuMsg::Preview => return self.podcast_preview_update(crate::models::podcasts::PodcastPreviewMsg::Open),
            PodcastMenuMsg::Close => self.views.podcast_menu = None,
            PodcastMenuMsg::Go | PodcastMenuMsg::Pin | PodcastMenuMsg::Follow => {
                let Some(m) = self.views.podcast_menu.take() else { return false };
                let following = match (msg, m.followed, m.directory) {
                    (PodcastMenuMsg::Go, Some((id, _)), _) => Msg::Go(Route::Podcast(id)),
                    (PodcastMenuMsg::Pin, Some((id, pinned)), _) => Msg::Podcasts(PodcastsMsg::Pin(id, !pinned)),
                    (PodcastMenuMsg::Follow, _, Some((l, i))) => Msg::Podcasts(PodcastsMsg::Follow(l, i)),
                    _ => return true,
                };
                return self.handle(following);
            }
        }
        true
    }
}
