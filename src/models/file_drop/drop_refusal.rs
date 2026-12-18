/// Rien à lire : pourquoi, et les formats acceptés si c'est la raison.
#[derive(Debug, Clone, PartialEq)]
pub struct DropRefusal {
    pub title: String,
    pub text: String,
    pub formats: bool,
}
