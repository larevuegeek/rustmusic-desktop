/// Le mode « Personnaliser » de l'accueil.
#[derive(Debug, Clone, PartialEq)]
pub enum HomeMsg {
    Customize(bool),
    /// Affiche ou masque un bloc.
    Show(&'static str, bool),
    /// Monte (`true`) ou descend un bloc d'un rang.
    Move(&'static str, bool),
}
