use crate::app::resources::assets::Assets;
use crate::app::resources::css;
use crate::component::{FilterChip, MenuItem};
use crate::mapper::shared::label::or_untitled;
use crate::models::app::Msg;
use crate::models::shared::FacetMenu;
use karbon_ui::ui::prelude::*;

/// Les filtres Genre, Année, Qualité : une pastille et son menu chacun.
#[derive(Default)]
pub struct FacetFilters {
    pub menus: Vec<FacetMenu>,
}

impl Component<Assets> for FacetFilters {
    fn render(self, cx: &TemplateContext<'_, Assets>, mut slots: Slots) -> Element {
        ui_file!("/ui/templates/shared/menus/FacetFilters.ui", context = cx, slots = slots, styles = css)
    }
}
