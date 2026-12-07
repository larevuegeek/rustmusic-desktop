use crate::models::app::Msg;

/// Un bouton qu'on peut masquer, montré tel qu'il apparaît dans l'interface.
#[derive(Debug, Clone)]
pub struct ShownButton {
    pub label: String,
    /// Icônes du vrai bouton (deux pour Précédent et suivant).
    pub icons: &'static [&'static str],
    /// Bouton avec texte (accueil) plutôt qu'une simple icône.
    pub wide: bool,
    pub checked: bool,
    pub disabled: bool,
    pub title: Option<String>,
    pub msg: Msg,
}

impl ShownButton {
    /// Infobulle : le titre s'il y en a un, sinon le libellé.
    pub fn tooltip(&self) -> &str {
        self.title.as_deref().unwrap_or(&self.label)
    }
}
