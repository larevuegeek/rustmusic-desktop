/// Image agrandie par-dessus l'application.
#[derive(Debug, Clone, PartialEq)]
pub enum ZoomedImage {
    /// La pochette du lecteur, qui suit le morceau.
    Player,
    /// Une image fixe : pochette d'album, portrait d'artiste (`round`).
    Image { src: String, round: bool },
}
