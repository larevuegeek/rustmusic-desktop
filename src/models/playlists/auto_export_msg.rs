/// Export automatique des playlists (Réglages › Stockage, menu d'une playlist).
#[derive(Debug, Clone, PartialEq)]
pub enum AutoExportMsg {
    ChooseDir,
    /// « m3u8 » ou « m3u ».
    Format(&'static str),
    Relative,
    /// Option d'une playlist, inversée.
    Toggle(i64),
    Now,
}
