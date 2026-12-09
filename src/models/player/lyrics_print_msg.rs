use crate::models::player::*;

/// Fenêtre d'impression des paroles.
#[derive(Debug, Clone, PartialEq)]
pub enum LyricsPrintMsg {
    Open,
    Size(PrintSize),
    Centered(bool),
    Columns(u8),
    Toggle(PrintPart),
    Print,
}
