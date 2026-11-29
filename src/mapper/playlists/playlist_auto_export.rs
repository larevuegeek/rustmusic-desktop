//! Réglages › Stockage : le groupe « Export automatique des playlists ».

use crate::app::music_app::MusicApp;
use karbon_ui::intl;
use karbon_ui::intl::t;
use crate::models::app::{Choice, Msg};
use crate::models::playlists::AutoExportMsg;
use crate::models::settings::{Control, Ghost, OptionGroup, OptionRow};
use crate::service::playlist::auto_export::{DIR_KEY, FORMAT_KEY, RELATIVE_KEY};

impl MusicApp {
    pub(crate) fn settings_auto_export(&self) -> OptionGroup {
        let msg = |m: AutoExportMsg| Msg::AutoExport(m);
        let st = &self.views.settings.storage;
        let dir = self.data.setting(DIR_KEY).filter(|d| !d.is_empty()).map(str::to_string);
        let m3u = self.data.setting(FORMAT_KEY) == Some("m3u");
        let relative = self.data.setting(RELATIVE_KEY) != Some("false");
        let format = [("m3u8", ".m3u8"), ("m3u", ".m3u")]
            .into_iter()
            .map(|(v, label)| Choice { label: label.into(), icon: String::new(), active: (v == "m3u") == m3u, msg: msg(AutoExportMsg::Format(v)), icon_only: false })
            .collect();
        let marked: Vec<&str> = self.data.playlists.iter().filter(|p| p.auto_export).map(|p| p.name.as_str()).collect();
        let mut rows = vec![
            self.keep(
                OptionRow::new(
                    "export_dir",
                    t("playlist_export.dir"),
                    dir.clone().unwrap_or_else(|| t("playlist_export.dir_none")),
                    Control::Buttons(vec![Ghost::new(
                        "material-symbols:folder-open-outline-rounded",
                        t(if dir.is_some() { "playlist_export.change_dir" } else { "playlist_export.choose_dir_btn" }),
                        msg(AutoExportMsg::ChooseDir),
                    )]),
                ),
                "m3u m3u8 export playlist clé usb téléphone android dossier",
            ),
            self.keep(OptionRow::new("export_format", t("playlist_export.format"), t("playlist_export.format_desc"), Control::Segmented(format, true)), "m3u m3u8 format"),
            self.keep(
                OptionRow::new("export_relative", t("playlist_export.relative"), t("playlist_export.relative_desc"), Control::Toggle(msg(AutoExportMsg::Relative), relative)),
                "chemins relatifs android",
            ),
        ];
        if dir.is_some() {
            // De cet ordinateur, hors mix du jour.
            let exportable: Vec<_> = self.data.playlists.iter().filter(|p| p.server_id.is_none() && !p.is_mix).collect();
            if exportable.is_empty() {
                rows.push(self.keep(OptionRow::new("export_none", t("playlist_export.no_playlist"), t("playlist_export.no_playlist_desc"), Control::None), ""));
            }
            for p in exportable {
                let desc = t(if p.auto_export { "playlist_export.row_on" } else { "playlist_export.row_off" });
                let row = OptionRow::new(&format!("export_pl_{}", p.id), p.name.clone(), desc, Control::Toggle(msg(AutoExportMsg::Toggle(p.id)), p.auto_export));
                rows.push(self.keep(row, &format!("export m3u playlist {}", p.name)));
            }
        }
        let summary = match &st.export_report {
            Some(r) => {
                let mut text = t("playlist_export.done")
                    .replace("{n}", &r.playlists.to_string())
                    .replace("{w}", &r.written.to_string())
                    .replace("{t}", &intl::number(r.tracks as i64));
                if r.absolute > 0 {
                    text += &format!(" · {}", t("playlist_export.absolute").replace("{n}", &r.absolute.to_string()));
                }
                if r.skipped > 0 {
                    text += &format!(" · {}", t("playlist_export.skipped").replace("{n}", &r.skipped.to_string()));
                }
                text
            }
            None if !marked.is_empty() => {
                let mut names = marked.iter().take(3).copied().collect::<Vec<_>>().join(", ");
                if marked.len() > 3 {
                    names.push('…');
                }
                t("playlist_export.marked").replace("{n}", &marked.len().to_string()).replace("{names}", &names)
            }
            None => t(if dir.is_some() { "playlist_export.none_marked" } else { "playlist_export.choose_first" }),
        };
        rows.push(self.keep(
            OptionRow::new(
                "export_now",
                t("playlist_export.now"),
                summary,
                Control::Buttons(vec![Ghost::new("material-symbols:sync-saved-locally-outline-rounded", t("playlist_export.now_btn"), msg(AutoExportMsg::Now))
                    .busy(st.exporting)
                    .disabled(marked.is_empty() || dir.is_none())]),
            ),
            "exporter maintenant m3u",
        ));
        self.option_group("playlist_export", Some(t("playlist_export.title")), Some(t("playlist_export.hint")), Some("settings.playlist_export_group"), rows)
    }
}
