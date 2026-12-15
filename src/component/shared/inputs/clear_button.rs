use crate::app::resources::assets::Assets;
use crate::app::resources::css;
use crate::component::Icon;
use crate::models::app::Msg;
use karbon_ui::ui::prelude::*;

/// La croix qui vide un champ de recherche, à montrer quand il est rempli.
#[derive(Default)]
pub struct ClearButton {
    pub msg: Option<Msg>,
}

impl Component<Assets> for ClearButton {
    fn render(self, cx: &TemplateContext<'_, Assets>, _: Slots) -> Element {
        let msg = self.msg.expect("ClearButton needs a message");
        let label = karbon_ui::intl::t("common.clear");
        ui_file!("/ui/templates/shared/inputs/ClearButton.ui", context = cx, styles = css)
    }
}
