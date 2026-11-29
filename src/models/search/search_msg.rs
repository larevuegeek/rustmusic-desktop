#[derive(Debug, Clone, PartialEq)]
pub enum SearchMsg {
    Filter(&'static str),
    Open(usize),
    /// Menu d'un morceau trouvé (rang dans `results`).
    Menu(usize),
    PlayAll,
}
