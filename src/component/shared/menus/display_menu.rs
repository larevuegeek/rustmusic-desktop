use crate::app::resources::assets::Assets;
use crate::app::resources::css;
use crate::component::Icon;
use crate::models::albums::RowDensity;
use crate::models::app::{Menu, Msg};
use karbon_ui::intl::t;
use karbon_ui::ui::animation::Effect;
use karbon_ui::ui::prelude::*;

/// Bouton « ⋯ » des options d'affichage d'une liste de titres : densité des lignes et,
/// si `covers` est donné, l'interrupteur des jaquettes.
#[derive(Default)]
pub struct DisplayMenu {
    /// Identifiant du déclencheur (`Menu::Popup`).
    pub anchor: &'static str,
    pub open: bool,
    pub density: RowDensity,
    pub covers: Option<bool>,
    pub on_covers: Option<Msg>,
}

/// Choix de densité du menu, avec sa miniature.
struct DensityOption {
    density: RowDensity,
    label: String,
    active: bool,
    msg: Msg,
}

impl Component<Assets> for DisplayMenu {
    fn render(self, cx: &TemplateContext<'_, Assets>, _: Slots) -> Element {
        let id = self.anchor;
        let densities: Vec<DensityOption> = RowDensity::ALL
            .into_iter()
            .map(|d| {
                let label = match d {
                    RowDensity::Compact => "display_menu.compact",
                    RowDensity::Standard => "display_menu.standard",
                    RowDensity::Airy => "display_menu.airy",
                };
                DensityOption { density: d, label: t(label), active: d == self.density, msg: Msg::Density(d) }
            })
            .collect();
        // Lignes de la miniature : longueur du titre (%).
        let rows = [(0, 86.), (1, 62.), (2, 74.)];
        let covers = self.covers.unwrap_or(false);
        // Interrupteur : fond qui glisse et pouce décalé de 16 px.
        let fill = Effect::new().translate_percent(if covers { 0. } else { -100. }, 0.);
        let thumb = Effect::new().translate(if covers { 16. } else { 0. }, 0.);
        let on_covers = self.on_covers.clone().unwrap_or(Msg::Noop);
        ui_file!("/ui/templates/shared/menus/DisplayMenu.ui", context = cx, styles = css)
    }
}
