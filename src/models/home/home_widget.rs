/// Un bloc de l'accueil, tel que le mode « Personnaliser » le présente.
pub struct HomeWidget {
    pub key: &'static str,
    pub label: String,
    pub visible: bool,
    pub first: bool,
    pub last: bool,
}
