/// Un morceau du texte d'un tag : du texte, ou un séparateur (`cut` : coupe avec le choix courant).
pub(crate) struct TagSegment {
    pub text: String,
    pub delimiter: bool,
    pub cut: bool,
}
