use crate::app::resources::assets::Assets;
use crate::app::resources::css;
use crate::component::*;
use crate::helper::covers::mosaic;
use karbon_ui::ui::prelude::*;

/// Une pochette, quatre en mosaïque, ou une icône : remplit son parent.
#[derive(Default)]
pub struct CoverTile {
    pub covers: Vec<String>,
    pub icon: &'static str,
    pub icon_size: f32,
}

impl Component<Assets> for CoverTile {
    fn render(self, cx: &TemplateContext<'_, Assets>, _: Slots) -> Element {
        let size = if self.icon_size == 0. { 20. } else { self.icon_size };
        ui_file!("/ui/templates/shared/display/CoverTile.ui", context = cx, styles = css)
    }
}
