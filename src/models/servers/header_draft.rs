/// Un en-tête privé en cours de saisie ; `basic` : identifiant et mot de passe, envoyés en
/// `Authorization: Basic`.
#[derive(Clone, Default, PartialEq)]
pub struct HeaderDraft {
    pub name: String,
    pub value: String,
    pub basic: bool,
    pub user: String,
}

/// La valeur est un secret : jamais dans un journal.
impl std::fmt::Debug for HeaderDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeaderDraft").field("name", &self.name).field("basic", &self.basic).finish_non_exhaustive()
    }
}

/// Ce qu'ajoute un bouton de la section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderPreset {
    Custom,
    Basic,
    /// Jeton de service Cloudflare Access : deux en-têtes.
    Cloudflare,
}

/// Une ligne affichée de la section.
#[derive(Debug, Clone, PartialEq)]
pub struct ProxyRow {
    pub i: usize,
    pub basic: bool,
    pub name: String,
    pub value: String,
    pub user: String,
    pub error: bool,
}
