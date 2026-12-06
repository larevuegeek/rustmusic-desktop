#[derive(Debug, Clone, PartialEq)]
pub enum MaintenanceMsg {
    /// Séparateur coché ou décoché.
    Delimiter(char),
    Split,
    Keep,
}
