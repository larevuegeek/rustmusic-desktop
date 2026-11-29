//! L'inventaire « À corriger », mis en forme.

use crate::app::music_app::MusicApp;
use crate::models::tags::{AuditLine, AuditSection, AuditView};
use karbon_ui::intl;
use karbon_ui::intl::t;

/// Ce qui empêche de retrouver un morceau d'abord.
const ORDER: [(&str, &str); 5] = [
    ("essential", "lucide:circle-alert"),
    ("coherence", "lucide:git-compare-arrows"),
    ("duplicate", "lucide:copy"),
    ("incomplete", "lucide:circle-dashed"),
    ("blocked", "lucide:lock"),
];

impl MusicApp {
    pub fn audit_view(&self) -> AuditView {
        let a = &self.views.tag_audit;
        let groups = a.report.as_ref().map(|r| r.groups.as_slice()).unwrap_or_default();
        let sections: Vec<AuditSection> = ORDER
            .iter()
            .filter_map(|&(severity, icon)| {
                let lines: Vec<AuditLine> = groups
                    .iter()
                    .enumerate()
                    .filter(|(_, g)| g.severity == severity)
                    .map(|(index, g)| {
                        let mut samples = g.samples.join(" · ");
                        if g.count > g.samples.len() {
                            samples.push_str(" …");
                        }
                        AuditLine { index, label: t(&format!("audit.kind.{}", g.kind)), samples, count: intl::number(g.count as i64) }
                    })
                    .collect();
                (!lines.is_empty()).then(|| AuditSection { severity, label: t(&format!("audit.severity.{severity}")), icon, lines })
            })
            .collect();
        let summary = match &a.report {
            _ if a.loading => t("audit.scanning"),
            Some(r) => format!("{} / {} {}", intl::number(a.concerned as i64), intl::number(r.scanned as i64), t("audit.tracks_concerned")),
            None => String::new(),
        };
        AuditView {
            loading: a.loading,
            skeleton: a.loading && a.report.is_none(),
            error: a.error.clone(),
            summary,
            all_good: a.report.is_some() && sections.is_empty(),
            sections,
        }
    }
}
