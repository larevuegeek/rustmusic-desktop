use crate::app::resources::assets::Assets;
use crate::app::resources::css;
use crate::models::tracks::Tier;
use karbon_ui::ui::prelude::*;

/// La plaque d'une qualité (« HR », « CD », « Hi-Res ») : `size` « lg », « sm » ou mini badge.
#[derive(Default)]
pub struct QualityPlate {
    pub tier: Option<Tier>,
    pub text: String,
    pub size: &'static str,
}

impl Component<Assets> for QualityPlate {
    fn render(self, cx: &TemplateContext<'_, Assets>, _: Slots) -> Element {
        let tier = self.tier.unwrap_or(Tier::Lossy);
        ui_file!("/ui/templates/shared/display/QualityPlate.ui", context = cx, styles = css)
    }
}
