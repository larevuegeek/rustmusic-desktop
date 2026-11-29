use crate::models::library::FetchKind;

/// La pastille d'une récupération dans la barre d'état.
pub struct FetchView {
    pub kind: FetchKind,
    pub icon: &'static str,
    pub task: String,
    pub percent: f32,
    pub percent_label: String,
    pub counter: String,
    pub detail: String,
    pub stopping: bool,
}
