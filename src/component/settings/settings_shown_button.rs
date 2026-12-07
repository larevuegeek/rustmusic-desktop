use crate::app::resources::assets::Assets;
use crate::component::Icon;
use crate::app::resources::css;
use crate::models::settings::ShownButton;
use karbon_ui::ui::prelude::*;

#[derive(Default)]
pub struct ShownButtonTile {
    pub b: Option<ShownButton>,
}

impl Component<Assets> for ShownButtonTile {
    fn render(self, cx: &TemplateContext<'_, Assets>, _: Slots) -> Element {
        ui_file!("/ui/templates/settings/shared/ShownButtonTile.ui", context = cx, styles = css)
    }
}
