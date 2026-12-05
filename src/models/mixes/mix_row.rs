use crate::models::albums::Carousel;
use crate::models::app::Msg;
use crate::models::mixes::MixTile;

/// Une rangée de mix de l'accueil (« Vos mix », décennies) et son lien « Tout voir ».
pub struct MixRow {
    pub carousel: Carousel<MixTile>,
    pub link: Msg,
    pub link_label: String,
}
