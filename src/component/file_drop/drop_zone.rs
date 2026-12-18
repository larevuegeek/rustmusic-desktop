use crate::app::resources::assets::Assets;
use crate::app::resources::css;
use karbon_ui::ui::prelude::*;

/// Une moitié de l'écran de dépôt : son dessin, ce qu'elle fait ; `on` quand elle est visée.
#[derive(Default)]
pub struct DropZone {
    pub title: String,
    pub detail: String,
    pub on: bool,
}

impl Component<Assets> for DropZone {
    fn render(self, cx: &TemplateContext<'_, Assets>, mut slots: Slots) -> Element {
        ui_file!("/ui/templates/file_drop/DropZone.ui", context = cx, slots = slots, styles = css)
    }
}
