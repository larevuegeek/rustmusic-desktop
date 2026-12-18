use crate::app::resources::assets::Assets;
use crate::app::resources::css;
use crate::component::{Icon, MenuItem, MenuSelect, SearchField, SegmentedControl, ToolbarButton};
use crate::models::app::Msg;
use crate::models::shared::Toolbar;
use crate::models::tracks::SelectionMsg;
use karbon_ui::intl::t;
use karbon_ui::ui::prelude::*;

/// La barre d'outils commune des listes et des fiches. Emplacements : « recherche »
/// (recherche propre à la page), « filtres », « gauche » (après les filtres).
#[derive(Default)]
pub struct ListToolbar {
    pub bar: Toolbar,
}

impl Component<Assets> for ListToolbar {
    fn render(self, cx: &TemplateContext<'_, Assets>, mut slots: Slots) -> Element {
        let bar = &self.bar;
        ui_file!("/ui/templates/shared/toolbar/ListToolbar.ui", context = cx, slots = slots, styles = css)
    }
}
