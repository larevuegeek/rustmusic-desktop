/// Un geste de molette sur le volume : `fine` (Maj) va de 1 en 1 au lieu de 5.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VolumeWheel {
    /// Défilement en pixels, négatif vers le haut.
    pub delta: f32,
    pub fine: bool,
}

/// Petits pas d'un pavé tactile, additionnés jusqu'à faire un cran.
#[derive(Clone, Copy, Debug, Default)]
pub struct WheelNotches {
    pub(crate) rest: f32,
}
