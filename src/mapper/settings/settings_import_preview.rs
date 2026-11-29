use crate::models::layout::{Popin, PopinBody};
use crate::models::settings::ImportPreview;
use karbon_ui::intl::{self, t};

impl Popin {
    pub fn import_preview(&self) -> Option<&ImportPreview> {
        match &self.body {
            PopinBody::ImportPreview(p) => Some(p),
            _ => None,
        }
    }
}

impl ImportPreview {
    /// « Export de la version 0.4.4, du 12/03/2026 14:05 ».
    pub fn source(&self) -> String {
        let r = &self.report;
        let date = chrono::DateTime::parse_from_rfc3339(&r.exported_at)
            .map(|d| d.with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string())
            .unwrap_or_else(|_| r.exported_at.clone());
        t("settings.import_preview_source").replace("{version}", &r.app_version).replace("{date}", &date)
    }

    pub fn matched(&self) -> usize {
        self.report.tracks_matched_by_path + self.report.tracks_matched_by_tags
    }

    pub fn total(&self) -> usize {
        self.matched() + self.report.tracks_missing
    }

    /// Part retrouvée, en pourcentage de la jauge.
    pub fn matched_share(&self) -> f32 {
        match self.total() {
            0 => 0.,
            n => self.matched() as f32 * 100. / n as f32,
        }
    }

    pub fn missing_label(&self) -> String {
        let n = self.report.tracks_missing;
        let key = if n == 1 { "settings.import_preview_missing_one" } else { "settings.import_preview_missing_n" };
        t(key).replace("{n}", &intl::number(n as i64))
    }
}
