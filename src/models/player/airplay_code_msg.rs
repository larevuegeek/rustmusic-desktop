use karbon_ui::ui::runtime::Key;

/// Fenêtre du code AirPlay 2.
#[derive(Clone, PartialEq)]
pub enum AirplayCodeMsg {
    Code(String),
    KeyDown(Key),
    Submit,
    /// Demande un nouveau code à l'appareil.
    Retry,
    /// Choisit l'appareil en AirPlay 1, sans code.
    UseAirplay1,
}

/// Le code n'est jamais écrit.
impl std::fmt::Debug for AirplayCodeMsg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Code(_) => "Code(…)",
            Self::KeyDown(_) => "KeyDown(…)",
            Self::Submit => "Submit",
            Self::Retry => "Retry",
            Self::UseAirplay1 => "UseAirplay1",
        })
    }
}
