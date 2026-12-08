//! L'inventaire « À corriger », mis en forme.

use crate::app::music_app::MusicApp;
use crate::models::tags::{AuditHealth, AuditLine, AuditSection, AuditView};
use karbon_ui::intl;
use karbon_ui::intl::t;

/// Ce qui empêche de retrouver un morceau d'abord ; icône et couleur de chaque gravité,
/// lisibles sur les deux thèmes.
const ORDER: [(&str, &str, &str); 5] = [
    ("essential", "lucide:circle-alert", "#e5484d"),
    ("coherence", "lucide:git-compare-arrows", "#e08a00"),
    ("duplicate", "lucide:copy", "#8b5cf6"),
    ("incomplete", "lucide:circle-dashed", "#0ea5e9"),
    ("blocked", "lucide:lock", "#8a8f98"),
];

impl MusicApp {
    pub fn audit_view(&self) -> AuditView {
        let a = &self.views.tag_audit;
        let groups = a.report.as_ref().map(|r| r.groups.as_slice()).unwrap_or_default();
        let sections: Vec<AuditSection> = ORDER
            .iter()
            .filter_map(|&(severity, icon, color)| {
                // Jauges à l'échelle de la gravité : une petite catégorie reste lisible.
                let largest = groups.iter().filter(|g| g.severity == severity).map(|g| g.count).max().unwrap_or(1).max(1) as f32;
                let lines: Vec<AuditLine> = groups
                    .iter()
                    .enumerate()
                    .filter(|(_, g)| g.severity == severity)
                    .map(|(index, g)| {
                        let mut samples = g.samples.join(" · ");
                        if g.count > g.samples.len() {
                            samples.push_str(" …");
                        }
                        AuditLine {
                            index,
                            label: t(&format!("audit.kind.{}", g.kind)),
                            samples,
                            count: intl::number(g.count as i64),
                            share: (g.count as f32 / largest * 100.).max(2.),
                        }
                    })
                    .collect();
                (!lines.is_empty()).then(|| AuditSection {
                    severity,
                    label: t(&format!("audit.severity.{severity}")),
                    hint: t(&format!("audit.severity_hint.{severity}")),
                    icon,
                    color,
                    lines,
                })
            })
            .collect();
        let summary = match &a.report {
            _ if a.loading => t("audit.scanning"),
            Some(r) => format!("{} / {} {}", intl::number(a.concerned as i64), intl::number(r.scanned as i64), t("audit.tracks_concerned")),
            None => String::new(),
        };
        let health = a.report.as_ref().filter(|r| r.scanned > 0).map(|r| {
            let clean = r.scanned.saturating_sub(a.concerned) as f32 / r.scanned as f32 * 100.;
            AuditHealth {
                percent: format!("{} %", clean.floor()),
                bar: clean.max(1.),
                detail: t("audit.to_review")
                    .replace("{n}", &intl::number(a.concerned as i64))
                    .replace("{total}", &intl::number(r.scanned as i64)),
            }
        });
        AuditView {
            loading: a.loading,
            health,
            skeleton: a.loading && a.report.is_none(),
            error: a.error.clone(),
            summary,
            all_good: a.report.is_some() && sections.is_empty(),
            sections,
        }
    }
}
