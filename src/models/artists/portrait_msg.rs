use crate::models::artists::PortraitSource;

#[derive(Debug, Clone, PartialEq)]
pub enum PortraitMsg {
    Query(String),
    Search,
    Source(PortraitSource),
    Select(usize),
    /// Une image du disque.
    File,
    Remove,
    Apply,
}
