//! Boucle A-B du titre en cours : arrivée à B, la lecture reprend à A sans quitter le tampon.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::core::audio_player::output::SymphoniaSharedState;
use crate::core::audio_player::sample_store::Samples;
use crate::models::player::LoopRange;

/// Pas de boucle.
const OFF: u64 = u64::MAX;
/// B absent : la fin du titre.
const END: u32 = u32::MAX;

fn pack(a: u32, b: u32) -> u64 {
    (u64::from(a) << 32) | u64::from(b)
}

fn unpack(word: u64) -> (usize, usize) {
    ((word >> 32) as usize, (word & u64::from(u32::MAX)) as usize)
}

/// Bornes de la boucle d'une lecture, en images. Lues par le rappel audio : ni verrou, ni allocation.
pub struct TrackLoop {
    rate: u32,
    /// A et B dans un seul mot : jamais une borne neuve avec l'autre ancienne.
    bounds: AtomicU64,
    /// Bornes changées depuis la dernière lecture.
    changed: AtomicBool,
    /// B passé alors que A n'était pas encore décodé : on y revient dès qu'il l'est.
    late: AtomicBool,
    /// Images pas encore décodées au début du titre, après un saut lointain (de, à).
    hole: AtomicU64,
    /// La fin du tampon est celle du titre.
    ended: AtomicBool,
}

impl TrackLoop {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate.max(1),
            bounds: AtomicU64::new(OFF),
            changed: AtomicBool::new(false),
            late: AtomicBool::new(false),
            hole: AtomicU64::new(0),
            ended: AtomicBool::new(false),
        }
    }

    /// Pose, déplace ou retire la boucle (secondes).
    pub fn set(&self, range: Option<(f64, Option<f64>)>) {
        let frames = |secs: f64| (secs.max(0.0) * f64::from(self.rate)).round() as u64;
        let word = range.map_or(OFF, |(start, end)| {
            let (a, b) = (frames(start), end.map_or(u64::from(END), frames));
            // Au-delà de 32 bits (plus de 6 h en 192 kHz), pas de boucle.
            let fits = a < b && (b < u64::from(END) || end.is_none());
            if fits { pack(a as u32, b as u32) } else { OFF }
        });
        if self.bounds.swap(word, Ordering::AcqRel) != word {
            self.changed.store(true, Ordering::Release);
        }
    }

    /// (A, B) applicables à un tampon de `len` images ; B absent tant que la fin n'est pas décodée.
    pub fn span(&self, len: usize) -> Option<(usize, Option<usize>)> {
        let word = self.bounds.load(Ordering::Acquire);
        if word == OFF {
            return None;
        }
        let (a, b) = unpack(word);
        if self.ended.load(Ordering::Acquire) {
            let b = b.min(len);
            // Points au-delà de la vraie fin : le titre se joue normalement.
            return (b > a + self.rate as usize / 2).then_some((a, Some(b)));
        }
        Some((a, (b != END as usize).then_some(b)))
    }

    /// Fin du titre décodée et boucle active : la lecture ne s'arrête pas au bout du tampon.
    pub fn holds(&self, len: usize) -> bool {
        self.ended.load(Ordering::Acquire) && self.span(len).is_some()
    }

    pub fn take_changed(&self) -> bool {
        self.changed.swap(false, Ordering::AcqRel)
    }

    /// Un saut de l'utilisateur : un retour à A en attente n'a plus lieu d'être.
    pub fn sought(&self) {
        self.late.store(false, Ordering::Relaxed);
    }

    /// Un quart de seconde d'avance sur le décodeur.
    fn margin(&self) -> usize {
        self.rate as usize / 4
    }

    pub fn set_hole(&self, from: usize, to: usize) {
        let clamp = |v: usize| v.min(u32::MAX as usize) as u32;
        self.hole.store(pack(clamp(from), clamp(to)), Ordering::Release);
    }

    /// Titre suivant enchaîné sans blanc : tout son tampon est là.
    pub fn next_track(&self) {
        self.set_hole(0, 0);
        self.set_ended(true);
    }

    pub fn set_ended(&self, ended: bool) {
        self.ended.store(ended, Ordering::Release);
    }

    /// A est-il décodé, avec un peu d'avance ?
    fn ready(&self, a: usize) -> bool {
        let (from, to) = unpack(self.hole.load(Ordering::Acquire));
        from >= to || a >= to || a + self.margin() <= from
    }

    /// A posée derrière la lecture : la fenêtre d'un long morceau tâche de la garder.
    pub fn keep_from(&self, cursor: usize) -> Option<usize> {
        let word = self.bounds.load(Ordering::Acquire);
        let (a, b) = unpack(word);
        (word != OFF && a <= cursor && cursor <= b).then_some(a)
    }

    /// B passé et A plus gardée : l'image où le décodeur doit repartir.
    pub fn missed_return(&self) -> Option<usize> {
        let word = self.bounds.load(Ordering::Acquire);
        let (a, _) = unpack(word);
        (word != OFF && self.late.load(Ordering::Relaxed) && !self.ready(a)).then_some(a)
    }

    /// Le décodeur doit-il combler le début sans attendre la fin du fichier ? Oui si la lecture
    /// va revenir à un A encore vide, et que B est déjà décodé.
    pub fn needs_start(&self, cursor: usize, hole_end: usize, decoded: usize) -> bool {
        let word = self.bounds.load(Ordering::Acquire);
        let (a, b) = unpack(word);
        word != OFF && b != END as usize && a < hole_end && cursor <= b && decoded >= b + self.margin()
    }

    /// Lit le tampon complet depuis `cursor` (en échantillons), en revenant à A à chaque B.
    pub fn read<S: Samples + ?Sized>(&self, fb: &S, cursor: &AtomicUsize, out: &mut [f32], channels: usize) -> usize {
        let ch = channels.max(1);
        let from = cursor.load(Ordering::Acquire);
        let mut pos = from;
        let span = self.span(fb.len() / ch).map(|(a, b)| (a, b.map(|b| b * ch)));
        if self.take_changed() {
            // B posé « ici » : la lecture l'a déjà dépassé de peu, elle revient à A.
            let just_past = matches!(span, Some((_, Some(b))) if pos > b && pos - b < self.rate as usize * ch);
            self.late.store(just_past, Ordering::Relaxed);
        }
        let mut done = 0;
        loop {
            if let Some((a, b)) = span {
                let over = self.ended.load(Ordering::Acquire) && pos >= fb.len();
                if b == Some(pos) || over || self.late.load(Ordering::Relaxed) {
                    let ready = self.ready(a);
                    if ready {
                        pos = a * ch;
                    }
                    self.late.store(!ready, Ordering::Relaxed);
                }
            }
            let stop = match span {
                Some((_, Some(b))) if pos < b => b.min(fb.len()),
                _ => fb.len(),
            };
            let n = stop.saturating_sub(pos).min(out.len() - done);
            if n == 0 {
                break;
            }
            fb.copy_to(pos, &mut out[done..done + n]);
            pos += n;
            done += n;
        }
        // Un saut arrivé pendant la lecture garde la main.
        let _ = cursor.compare_exchange(from, pos, Ordering::AcqRel, Ordering::Relaxed);
        done
    }
}

/// Ce que lit une sortie : l'anneau du décodeur au tout début, puis le tampon complet. Tient la
/// position, complète par du silence et rend le nombre d'échantillons lus.
pub fn read_source(
    shared: &SymphoniaSharedState,
    position: &AtomicUsize,
    out: &mut [f32],
    pop: impl FnOnce(&mut [f32]) -> usize,
) -> usize {
    let ch = shared.output_channels.max(1) as usize;
    let loops = &shared.loops;
    let mut done = 0;
    if shared.current_source.load(Ordering::Acquire) == 0 {
        // B avant même la bascule sur le tampon complet : on s'arrête dessus.
        let played = position.load(Ordering::Relaxed);
        let left = match loops.span(usize::MAX) {
            Some((_, Some(b))) if played <= b => Some((b - played) * ch),
            _ => None,
        };
        let limit = left.unwrap_or(usize::MAX).min(out.len());
        done = pop(&mut out[..limit]);
        if done > 0 && !shared.seek_flush.load(Ordering::Relaxed) {
            position.fetch_add(done / ch, Ordering::Relaxed);
        }
        if left != Some(done) || !switch_to_buffer(shared, played * ch + done) {
            out[done..].fill(0.0);
            return done;
        }
    }
    if shared.is_full_buffer_ready.load(Ordering::Relaxed) {
        if let Ok(fb) = shared.full_buffer_data.read() {
            done += loops.read(&*fb, &shared.full_buffer_cursor, &mut out[done..], ch);
        }
    }
    out[done..].fill(0.0);
    if done > 0 && !shared.seek_flush.load(Ordering::Relaxed) {
        let cursor = shared.full_buffer_cursor.load(Ordering::Relaxed);
        position.store(cursor / ch, Ordering::Relaxed);
    }
    done
}

/// Quitte l'anneau pour le tampon complet, qui garde tout depuis le début. Sous le verrou du
/// décodeur, qui fait la même bascule de son côté.
pub fn switch_to_buffer(shared: &SymphoniaSharedState, cursor: usize) -> bool {
    let Ok(fb) = shared.full_buffer_data.read() else { return false };
    if fb.len() < cursor {
        return false;
    }
    if shared.current_source.load(Ordering::Acquire) == 0 {
        shared.full_buffer_cursor.store(cursor, Ordering::Release);
        shared.is_full_buffer_ready.store(true, Ordering::Relaxed);
        shared.current_source.store(1, Ordering::Release);
    }
    true
}

/// La boucle demandée et le titre que joue le lecteur local.
struct Registry {
    wanted: Option<LoopRange>,
    playing: Option<(PathBuf, Arc<TrackLoop>)>,
}

static REGISTRY: Mutex<Registry> = Mutex::new(Registry { wanted: None, playing: None });

fn registry() -> MutexGuard<'static, Registry> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

impl Registry {
    fn apply(&self) {
        let Some((path, bounds)) = &self.playing else { return };
        bounds.set(self.wanted.as_ref().filter(|w| w.path == *path).map(|w| (w.start, w.end)));
    }

    fn want(&mut self, range: Option<LoopRange>, pending: bool) {
        if self.wanted == range {
            return;
        }
        self.wanted = range;
        // Titre suivant déjà enchaîné par le rappel audio : `follow` appliquera la bonne boucle.
        if !pending {
            self.apply();
        }
    }
}

/// La boucle voulue ; elle ne vaut que pour son titre.
pub fn set(range: Option<LoopRange>) {
    let pending = crate::core::audio_player::preload::promotion_pending();
    registry().want(range, pending);
}

/// Une lecture commence : ses bornes, `rate` images par seconde.
pub fn begin(path: &Path, rate: u32) -> Arc<TrackLoop> {
    let bounds = Arc::new(TrackLoop::new(rate));
    let mut registry = registry();
    registry.playing = Some((path.to_path_buf(), bounds.clone()));
    registry.apply();
    bounds
}

/// La même lecture passe au titre suivant, enchaîné sans blanc.
pub fn follow(path: &Path) {
    let mut registry = registry();
    if let Some((playing, _)) = &mut registry.playing {
        *playing = path.to_path_buf();
    }
    registry.apply();
}

#[cfg(test)]
mod tests;
