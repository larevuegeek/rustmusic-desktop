/// La moitié de la fenêtre sous le pointeur : lire à gauche, ajouter à droite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropSide {
    Left,
    Right,
}
