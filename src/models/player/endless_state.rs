/// Lecture sans fin : la suite demandée à la fin de la file.
#[derive(Debug, Default)]
pub struct EndlessState {
    /// Dernier titre (`queue_id`) pour lequel une suite a été demandée.
    pub asked: Option<String>,
    pub pending: bool,
    /// La file est finie : la suite se lance à son arrivée.
    pub play: bool,
}
