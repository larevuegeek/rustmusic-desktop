/// La marque d'un morceau de serveur : icône, rouge (serveur injoignable), infobulle.
#[derive(Debug, Clone, PartialEq)]
pub struct CloudMark {
    pub icon: &'static str,
    pub unreachable: bool,
    pub title: String,
}
