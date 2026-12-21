//! L'accueil personnalisé : blocs masqués, ordre, tailles et hauteurs, gardés dans les
//! réglages ; l'historique annule ou rétablit un geste entier.

use crate::app::music_app::MusicApp;
use crate::mapper::home::*;
use crate::models::home::{HomeMsg, HomeResize, HomeSnapshot};
use karbon_ui::intl::{t, t_with};
use karbon_ui::ui::drag_drop::{DropPosition, PanPhase};

/// Pas d'historique gardés.
const HISTORY: usize = 60;

impl MusicApp {
    pub(crate) fn home_update(&mut self, msg: HomeMsg) -> bool {
        match msg {
            HomeMsg::Customize(on) => {
                self.views.home_customizing = on;
                self.views.home_edit = Default::default();
            }
            HomeMsg::Show(key, on) => {
                let mut next = self.data.home_snapshot();
                if key == RECENT_KEY {
                    next.recent = on;
                } else {
                    next.hidden.retain(|k| k != key);
                    if !on {
                        next.hidden.push(key.to_string());
                    }
                }
                self.views.home_edit.glow = on.then_some(key);
                self.home_commit(next);
            }
            HomeMsg::Subtitle(key, on) => {
                let mut next = self.data.home_snapshot();
                next.bare.retain(|k| k != key);
                if !on {
                    next.bare.push(key.to_string());
                }
                self.home_commit(next);
            }
            HomeMsg::Move(key, up) => {
                let mut next = self.data.home_snapshot();
                let Some(i) = next.order.iter().position(|k| *k == key) else { return false };
                let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < next.order.len()) };
                let Some(j) = j else { return false };
                next.order.swap(i, j);
                self.home_commit(next);
            }
            HomeMsg::Drop(e) => {
                let Some(dragged) = widget_at(e.source) else { return false };
                let before = e.position == DropPosition::Before;
                let cols = columns(self.home_content_width());
                let current = self.data.home_snapshot();
                let hidden = self.data.home_hidden_all();
                let at = if e.target >= FREE_KEYS {
                    let Some(after) = widget_at(e.target - FREE_KEYS).filter(|k| *k != dragged) else { return false };
                    DropAt::Free { after }
                } else {
                    let Some(target) = widget_at(e.target).filter(|k| *k != dragged) else { return false };
                    let visible: Vec<&'static str> = current.order.iter().copied().filter(|k| !hidden.iter().any(|h| h == k)).collect();
                    let alone = rows(&visible, &current.sizes, cols).iter().any(|r| r.len() == 1 && r[0].key == target && r[0].span == cols);
                    if alone { DropAt::Between { target, before } } else { DropAt::Beside { target, before } }
                };
                let (order, sizes) = drop(&current.order, &current.sizes, &hidden, dragged, at, cols);
                self.home_commit(HomeSnapshot { order, sizes, ..current });
            }
            HomeMsg::Size(key, size) => {
                let mut next = self.data.home_snapshot();
                next.sizes.insert(key, size);
                self.home_commit(next);
            }
            HomeMsg::ResizeWidth(key, e) => return self.home_resize(key, e, true),
            HomeMsg::ResizeHeight(key, e) => return self.home_resize(key, e, false),
            HomeMsg::ResetHeight(key) => {
                let mut next = self.data.home_snapshot();
                next.heights.remove(key);
                self.home_commit(next);
            }
            HomeMsg::Preset(key) => {
                let Some(p) = preset(key) else { return false };
                // Les sous-titres ne font pas partie des dispositions toutes faites.
                let next = HomeSnapshot {
                    bare: self.data.home_bare(),
                    order: p.order.to_vec(),
                    sizes: p.sizes(),
                    hidden: p.hidden.iter().filter(|k| **k != RECENT_KEY).map(|k| k.to_string()).collect(),
                    recent: !p.hidden.contains(&RECENT_KEY),
                    heights: Heights::new(),
                };
                self.home_commit(next);
            }
            HomeMsg::Reset => return self.home_update(HomeMsg::Preset("rows")),
            HomeMsg::Undo | HomeMsg::Redo => {
                let undo = msg == HomeMsg::Undo;
                let edit = &mut self.views.home_edit;
                let Some(snap) = (if undo { edit.undo.pop() } else { edit.redo.pop() }) else { return false };
                let current = self.data.home_snapshot();
                let edit = &mut self.views.home_edit;
                if undo { edit.redo.push(current) } else { edit.undo.push(current) }
                self.home_write(&snap);
            }
        }
        true
    }

    /// Enregistre `next` et garde l'état d'avant dans l'historique.
    fn home_commit(&mut self, next: HomeSnapshot) {
        let current = self.data.home_snapshot();
        if next == current {
            return;
        }
        self.home_remember(current);
        self.home_write(&next);
    }

    fn home_remember(&mut self, snap: HomeSnapshot) {
        let edit = &mut self.views.home_edit;
        edit.undo.push(snap);
        if edit.undo.len() > HISTORY {
            edit.undo.remove(0);
        }
        edit.redo.clear();
    }

    /// Une écriture par réglage modifié.
    fn home_write(&mut self, snap: &HomeSnapshot) {
        let current = self.data.home_snapshot();
        if snap.order != current.order {
            self.set_setting("home_order", serde_json::to_string(&snap.order).unwrap_or_default());
        }
        if snap.hidden != current.hidden {
            self.set_setting("home_hidden", serde_json::to_string(&snap.hidden).unwrap_or_default());
        }
        if snap.recent != current.recent {
            self.set_setting("show_recent_in_home", if snap.recent { "true" } else { "false" });
        }
        if snap.sizes != current.sizes {
            self.set_setting("home_sizes", sizes_json(&snap.sizes));
        }
        if snap.heights != current.heights {
            self.set_setting("home_heights", heights_json(&snap.heights));
        }
        if snap.bare != current.bare {
            self.set_setting("home_no_subtitle", serde_json::to_string(&snap.bare).unwrap_or_default());
        }
    }

    /// Poignées : l'état vit dans la vue pendant le geste, écrit une fois au relâchement.
    fn home_resize(&mut self, key: &'static str, e: karbon_ui::ui::drag_drop::PanEvent, width: bool) -> bool {
        match e.phase {
            PanPhase::Start => {
                let content = self.home_content_width();
                let cols = columns(content);
                let gap = gap(cols);
                let pitch = (content - gap * (cols - 1) as f32) / cols as f32 + gap;
                let sizes = self.data.home_sizes();
                let span = sizes.get(key).copied().unwrap_or_else(|| default_size(key)).span(cols);
                self.views.home_edit.resize = Some(HomeResize { key, span, height: e.parent_height, pitch });
                self.views.home_edit.live_sizes = Some(sizes);
                self.views.home_edit.live_heights = Some(self.data.home_heights());
                self.home_live(e, width)
            }
            PanPhase::Move => self.home_live(e, width),
            PanPhase::End => {
                let edit = &mut self.views.home_edit;
                let (sizes, heights) = (edit.live_sizes.take(), edit.live_heights.take());
                edit.resize = None;
                edit.bubble = None;
                if e.cancelled {
                    return true;
                }
                let mut next = self.data.home_snapshot();
                if let Some(s) = sizes {
                    next.sizes = s;
                }
                if let Some(h) = heights {
                    next.heights = h;
                }
                self.home_commit(next);
                true
            }
        }
    }

    fn home_live(&mut self, e: karbon_ui::ui::drag_drop::PanEvent, width: bool) -> bool {
        let Some(r) = self.views.home_edit.resize else { return false };
        let cols = columns(self.home_content_width());
        if width {
            let span = (r.span as f32 + e.dx / r.pitch).round().clamp(1., cols as f32) as u8;
            let size = Size::from_span(span, cols);
            let shown = size.span(cols);
            let label = match shown {
                1 => t("home.size_s"),
                n if n >= cols => t("home.size_full"),
                n => crate::helper::plural::count(n, "home.size_n", "home.size_n"),
            };
            let edit = &mut self.views.home_edit;
            edit.live_sizes.get_or_insert_with(Default::default).insert(r.key, size);
            edit.bubble = Some((r.key, format!("{} · {label}", size.key())));
        } else {
            // Voisins de la ligne : la hauteur de la ligne au départ et les hauteurs choisies.
            let hidden = self.data.home_hidden_all();
            let keys: Vec<&'static str> = self.data.home_order().into_iter().filter(|k| !hidden.iter().any(|h| h == k)).collect();
            let sizes = self.views.home_edit.live_sizes.clone().unwrap_or_else(|| self.data.home_sizes());
            let heights = self.data.home_heights();
            let mut neighbours = vec![r.height];
            if let Some(row) = rows(&keys, &sizes, cols).into_iter().find(|row| row.iter().any(|c| c.key == r.key)) {
                neighbours.extend(row.iter().filter(|c| c.key != r.key).filter_map(|c| heights.get(c.key)).map(|h| *h as f32));
            }
            let h = resized_height(r.height, e.dy, &neighbours).round() as u32;
            let edit = &mut self.views.home_edit;
            edit.live_heights.get_or_insert_with(Default::default).insert(r.key, h);
            edit.bubble = Some((r.key, t_with("home.height_px", &[("n", &h.to_string())])));
        }
        true
    }
}
