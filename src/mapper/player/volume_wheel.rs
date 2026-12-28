//! La molette sur le volume : barre de lecture, lecteur en grand, mini et micro-lecteur.

use karbon_ui::ui::runtime::WheelEvent;

use crate::models::app::Msg;
use crate::models::player::{VolumeWheel, WheelNotches};

/// Défilement (px) qui vaut un cran : moins qu'une ligne de souris, dix petits pas de pavé.
const NOTCH: f32 = 30.;
/// Pas du volume, puis avec Maj.
const STEP: i32 = 5;
const FINE_STEP: i32 = 1;

impl VolumeWheel {
    /// Maj + molette arrive comme un défilement horizontal.
    pub fn from_delta(x: f32, y: f32) -> Option<Self> {
        let fine = y == 0.;
        let delta = if fine { x } else { y };
        (delta != 0.).then_some(Self { delta, fine })
    }
}

impl WheelNotches {
    /// Crans vers le haut (+1) ou le bas (−1), 0 tant que le geste est trop court.
    pub fn add(&mut self, delta: f32) -> i32 {
        if self.rest * delta < 0. {
            self.rest = 0.;
        }
        self.rest += delta;
        if self.rest.abs() < NOTCH {
            return 0;
        }
        let up = self.rest < 0.;
        self.rest = 0.;
        if up { 1 } else { -1 }
    }

    /// Le volume après ce geste, `None` s'il ne change pas.
    pub fn volume(&mut self, volume: u8, wheel: VolumeWheel) -> Option<u8> {
        let step = if wheel.fine { FINE_STEP } else { STEP };
        let target = (i32::from(volume) + self.add(wheel.delta) * step).clamp(0, 100) as u8;
        (target != volume).then_some(target)
    }
}

fn message(locked: bool, x: f32, y: f32) -> Option<Msg> {
    if locked { None } else { VolumeWheel::from_delta(x, y).map(Msg::VolumeWheel) }
}

/// Gestionnaire `onwheel` du volume ; verrouillé (DoP), il ne fait rien.
pub fn volume_wheel(locked: bool) -> impl Fn(WheelEvent) -> Option<Msg> + 'static {
    move |e| message(locked, e.delta_x, e.delta_y)
}

#[cfg(test)]
mod tests;
