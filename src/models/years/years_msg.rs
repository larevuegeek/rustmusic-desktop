#[derive(Debug, Clone, PartialEq)]
pub enum YearsMsg {
    Order(bool),
    Jump(Option<i64>),
    Mix(i64, Option<i64>),
    /// La page de la période (décennie, année choisie).
    Open(i64, Option<i64>),
}
