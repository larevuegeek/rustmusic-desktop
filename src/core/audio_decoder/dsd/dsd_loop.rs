//! Boucle A-B d'un titre DSD : le lecteur revient de B à A à l'octet près, et la position suit
//! ce qu'on entend, pas ce qui est décodé d'avance.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::core::audio_decoder::dsd::dsd_container::DsdContainerReader;
use crate::core::audio_decoder::error::DecodeError;
use crate::core::audio_player::track_loop::TrackLoop;

/// Deux octets par canal : une trame DoP. Les bornes de `TrackLoop` se comptent ainsi.
const FRAME_BYTES: u64 = 2;

/// Images de boucle par seconde pour ce débit DSD.
pub fn frame_rate(dsd_rate: u32) -> u32 {
    dsd_rate / 16
}

/// Partagé entre le décodeur et le fil qui suit la lecture.
pub struct DsdLoopState {
    bounds: Arc<TrackLoop>,
    rate: u32,
    /// Images du titre, sans le remplissage de fin.
    total: usize,
    returns: Mutex<Returns>,
    /// Prochaine image que rendra le décodeur.
    read_at: AtomicUsize,
    /// Fichier fini : le décodeur attend un saut, une boucle ou la fermeture.
    ended: AtomicBool,
    closed: AtomicBool,
    /// Fichier coupé avant A : la boucle n'a rien à jouer.
    cut: AtomicBool,
}

/// Retours à A déjà décodés, pas encore entendus : (B, images à reculer).
#[derive(Default)]
struct Returns {
    queue: VecDeque<(usize, usize)>,
    /// Reste d'arrondi, quand la sortie n'est pas au débit DoP.
    residue: f64,
}

impl DsdLoopState {
    fn returns(&self) -> std::sync::MutexGuard<'_, Returns> {
        self.returns.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Position entendue : `position` compte les images jouées, on recule de la longueur de la
    /// boucle à chaque B entendu.
    pub fn settle(&self, position: &AtomicUsize, out_rate: u32) -> usize {
        let ratio = f64::from(out_rate) / f64::from(self.rate);
        let mut returns = self.returns();
        loop {
            let played = position.load(Ordering::Relaxed);
            match returns.queue.front() {
                Some(&(at, back)) if played as f64 >= at as f64 * ratio => {
                    let exact = back as f64 * ratio + returns.residue;
                    let back = exact.round();
                    returns.residue = exact - back;
                    returns.queue.pop_front();
                    position.fetch_sub((back as usize).min(played), Ordering::Relaxed);
                }
                _ => return played,
            }
        }
    }

    /// Bornes changées alors que du son est déjà en réserve : où repartir pour qu'elles agissent
    /// tout de suite. `None` : la réserve reste juste.
    pub fn resync(&self, position: &AtomicUsize, out_rate: u32) -> Option<f64> {
        if !self.bounds.take_changed() {
            return None;
        }
        let heard = self.settle(position, out_rate) as f64 / f64::from(out_rate);
        let queued = !self.returns().queue.is_empty();
        let secs = |frames: usize| frames as f64 / f64::from(self.rate);
        let Some((a, Some(b))) = self.bounds.span(self.total) else {
            return queued.then_some(heard);
        };
        if heard > secs(b) {
            // B posé « ici » : dépassé de peu, on revient à A ; plus loin, le titre va à sa fin.
            return if heard - secs(b) < 1.0 { Some(secs(a)) } else { queued.then_some(heard) };
        }
        let past_b = b < self.total && self.read_at.load(Ordering::Relaxed) > b;
        (queued || past_b).then_some(heard)
    }

    /// Le décodeur est au bout du fichier. Faux dès qu'il en repart.
    pub fn set_ended(&self, ended: bool) {
        self.ended.store(ended, Ordering::Release);
    }

    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }

    /// Une boucle posée après la fin du décodage : il y a de nouveau à lire.
    pub fn resumes(&self) -> bool {
        self.bounds.span(self.total).is_some() && !self.cut.load(Ordering::Relaxed)
    }

    /// Lecture finie : le décodeur peut s'arrêter.
    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
    }

    pub fn closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
}

/// Le lecteur DSD d'un titre, qui boucle.
pub struct LoopedDsd {
    inner: Box<dyn DsdContainerReader + Send>,
    state: Arc<DsdLoopState>,
    /// Octets rendus et octets lus par `inner`, par canal, depuis le début du titre.
    next: u64,
    read: u64,
}

impl LoopedDsd {
    pub fn new(inner: Box<dyn DsdContainerReader + Send>, bounds: Arc<TrackLoop>) -> (Self, Arc<DsdLoopState>) {
        let rate = frame_rate(inner.sample_rate()).max(1);
        // La durée est connue d'avance : la fin du titre vaut B dès le départ.
        bounds.set_ended(true);
        let state = Arc::new(DsdLoopState {
            bounds,
            rate,
            total: (inner.duration_seconds() * f64::from(rate) + 1e-6) as usize,
            returns: Mutex::default(),
            read_at: AtomicUsize::new(0),
            ended: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            cut: AtomicBool::new(false),
        });
        (Self { inner, state: state.clone(), next: 0, read: 0 }, state)
    }

    fn bytes_per_second(&self) -> f64 {
        f64::from(self.inner.sample_rate() / 8)
    }

    fn go_to(&mut self, byte: u64) -> Result<(), DecodeError> {
        // Un demi-octet de marge : l'arrondi des secondes ne retombe pas sur l'octet d'avant.
        let reached = self.inner.seek_to_seconds((byte as f64 + 0.5) / self.bytes_per_second())?;
        self.read = (reached * self.bytes_per_second()).round() as u64;
        self.next = byte;
        Ok(())
    }

    fn back_to(&mut self, a: usize) -> Result<(), DecodeError> {
        let at = (self.next / FRAME_BYTES) as usize;
        self.state.returns().queue.push_back((at, at.saturating_sub(a)));
        self.go_to(a as u64 * FRAME_BYTES)
    }
}

impl DsdContainerReader for LoopedDsd {
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn channel_count(&self) -> u8 {
        self.inner.channel_count()
    }

    fn duration_seconds(&self) -> f64 {
        self.inner.duration_seconds()
    }

    fn read_next_blocks(&mut self) -> Result<Option<Vec<Vec<u8>>>, DecodeError> {
        loop {
            let span = self.state.bounds.span(self.state.total).and_then(|(a, b)| Some((a, b?)));
            let limit = match span {
                Some((a, b)) => {
                    let (b, end) = (b as u64 * FRAME_BYTES, self.state.total as u64 * FRAME_BYTES);
                    if self.next == b || self.next >= end {
                        self.back_to(a)?;
                        continue;
                    }
                    // Sans le remplissage que le format ajoute après la fin.
                    if self.next < b { b } else { end }
                }
                None => u64::MAX,
            };
            // Bloc coupé à une borne qui n'est plus là : le reste est relu.
            if self.read > self.next {
                self.go_to(self.next)?;
            }
            let Some(mut blocks) = self.inner.read_next_blocks()? else {
                match span {
                    // Fichier plus court qu'annoncé : sa vraie fin vaut B.
                    Some((a, _)) if self.next > a as u64 * FRAME_BYTES => self.back_to(a)?,
                    _ => {
                        self.state.cut.store(span.is_some(), Ordering::Relaxed);
                        return Ok(None);
                    }
                }
                continue;
            };
            let len = blocks.first().map_or(0, Vec::len) as u64;
            let from = (self.next - self.read).min(len) as usize;
            let to = (limit - self.read).min(len) as usize;
            self.read += len;
            if from >= to {
                continue;
            }
            for block in &mut blocks {
                block.truncate(to);
                block.drain(..from);
            }
            self.next += (to - from) as u64;
            self.state.read_at.store((self.next / FRAME_BYTES) as usize, Ordering::Relaxed);
            return Ok(Some(blocks));
        }
    }

    fn seek_to_seconds(&mut self, seconds: f64) -> Result<f64, DecodeError> {
        let reached = self.inner.seek_to_seconds(seconds)?;
        {
            let mut returns = self.state.returns();
            returns.queue.clear();
            returns.residue = 0.0;
        }
        self.read = (reached * self.bytes_per_second()).round() as u64;
        self.next = self.read;
        self.state.read_at.store((self.next / FRAME_BYTES) as usize, Ordering::Relaxed);
        Ok(reached)
    }
}

/// Le décodeur doit-il quitter ce qu'il fait pour un saut ? Un saut dû à la boucle est posé ici,
/// sans écraser celui de l'utilisateur.
pub fn seek_due(state: &DsdLoopState, seek_position: &AtomicU64, position: &AtomicUsize, out_rate: u32) -> bool {
    if let Some(at) = state.resync(position, out_rate) {
        let _ = seek_position.compare_exchange(u64::MAX, at.to_bits(), Ordering::AcqRel, Ordering::Relaxed);
    }
    seek_position.load(Ordering::Relaxed) != u64::MAX
}

#[cfg(test)]
mod tests;
