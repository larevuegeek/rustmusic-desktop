/// Décalage des paroles (ms) : pendant le glissement, puis au relâchement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LyricsOffsetMsg {
    Slide(f64),
    Set(f64),
}
