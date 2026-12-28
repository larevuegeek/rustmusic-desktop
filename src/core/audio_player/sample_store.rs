//! Le morceau décodé, rangé par pages : il grandit sans rien recopier, et un long morceau n'en garde
//! qu'une fenêtre autour de la lecture (#132). Les indices restent ceux du morceau entier.

use std::collections::VecDeque;

/// Échantillons par page (1 Mo).
pub const PAGE: usize = 1 << 18;

/// Mémoire d'un morceau : 512 Mo, soit 25 min en 44,1 kHz stéréo. En dessous, tout est gardé.
pub const MAX_SAMPLES: usize = 512 * 1024 * 1024 / std::mem::size_of::<f32>();

type Page = Box<[f32]>;

/// Des échantillons lus depuis n'importe quel indice.
pub trait Samples {
    /// Indice de fin.
    fn len(&self) -> usize;
    /// Copie depuis `pos` ; l'appelant reste sous `len()`.
    fn copy_to(&self, pos: usize, out: &mut [f32]);
}

impl Samples for [f32] {
    fn len(&self) -> usize {
        <[f32]>::len(self)
    }

    fn copy_to(&self, pos: usize, out: &mut [f32]) {
        out.copy_from_slice(&self[pos..pos + out.len()]);
    }
}

#[derive(Default)]
pub struct SampleStore {
    /// `pages[i]` porte la page `first + i` ; `None` : pas (ou plus) décodée, lue comme du silence.
    pages: VecDeque<Option<Page>>,
    first: usize,
    start: usize,
    len: usize,
    held: usize,
    /// Page rendue par l'avant, reprise telle quelle à l'arrière.
    spare: Option<Page>,
    complete: bool,
    owner: u64,
}

/// Ce qu'une remise à zéro a retiré : à libérer hors du verrou.
pub struct Discarded(#[allow(dead_code)] VecDeque<Option<Page>>);

impl SampleStore {
    /// Au nom d'un décodeur : lui seul y écrit, jusqu'à la remise à zéro ou l'enchaînement.
    pub fn owned_by(owner: u64) -> Self {
        Self { owner, ..Self::default() }
    }

    pub fn owner(&self) -> u64 {
        self.owner
    }

    pub fn len(&self) -> usize {
        self.len
    }

    /// Premier échantillon gardé.
    pub fn start(&self) -> usize {
        self.start
    }

    /// Le début, comblé après un saut, est là.
    pub fn set_start(&mut self, start: usize) {
        self.start = start;
    }

    /// La fin du tampon est celle du morceau.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    pub fn set_complete(&mut self, complete: bool) {
        self.complete = complete;
    }

    /// Mémoire occupée, en échantillons.
    pub fn held(&self) -> usize {
        self.held * PAGE
    }

    pub fn extend_from_slice(&mut self, data: &[f32]) {
        self.write(self.len, data);
    }

    /// Écrit à partir de `pos` (jamais avant la première page) ; la fin suit si elle est dépassée.
    pub fn write(&mut self, mut pos: usize, mut data: &[f32]) {
        if self.pages.is_empty() {
            self.first = pos / PAGE;
        }
        while !data.is_empty() {
            let (page, offset) = (pos / PAGE, pos % PAGE);
            let n = data.len().min(PAGE - offset);
            // Une page d'avant la première : le début d'un morceau, comblé après un saut.
            while page < self.first {
                self.pages.push_front(None);
                self.first -= 1;
            }
            let index = page - self.first;
            while self.pages.len() <= index {
                self.pages.push_back(None);
            }
            if self.pages[index].is_none() {
                self.held += 1;
                let reused = self.spare.take();
                self.pages[index] = Some(reused.unwrap_or_else(|| vec![0.0; PAGE].into_boxed_slice()));
            }
            if let Some(samples) = &mut self.pages[index] {
                samples[offset..offset + n].copy_from_slice(&data[..n]);
            }
            pos += n;
            data = &data[n..];
        }
        self.len = self.len.max(pos);
    }

    /// Rend les pages entièrement avant `keep`, sans dépasser la fin. Vrai si de la place est faite.
    pub fn release_before(&mut self, keep: usize) -> bool {
        let mut freed = false;
        while self.pages.len() > 1 && (self.first + 1) * PAGE <= keep.min(self.len) {
            if let Some(mut page) = self.pages.pop_front().flatten() {
                self.held -= 1;
                page.fill(0.0);
                self.spare = Some(page);
                freed = true;
            }
            self.first += 1;
            self.start = self.start.max(self.first * PAGE);
        }
        freed
    }

    /// Vide tout et repart de l'échantillon `at` ; ce qui précède n'est plus là.
    #[must_use]
    pub fn restart(&mut self, at: usize) -> Discarded {
        self.first = at / PAGE;
        (self.start, self.len, self.held) = (at, at, 0);
        self.complete = false;
        Discarded(std::mem::take(&mut self.pages))
    }

    /// Vidé pour de bon : le décodeur qui y écrivait s'arrête.
    #[must_use]
    pub fn close(&mut self) -> Discarded {
        self.owner = 0;
        self.restart(0)
    }

    #[cfg(test)]
    pub fn to_vec(&self) -> Vec<f32> {
        let mut out = vec![0.0; self.len];
        self.copy_to(0, &mut out);
        out
    }
}

impl Samples for SampleStore {
    fn len(&self) -> usize {
        self.len
    }

    fn copy_to(&self, mut pos: usize, mut out: &mut [f32]) {
        while !out.is_empty() {
            let (page, offset) = (pos / PAGE, pos % PAGE);
            let n = out.len().min(PAGE - offset);
            let (part, rest) = out.split_at_mut(n);
            match page.checked_sub(self.first).and_then(|i| self.pages.get(i)) {
                Some(Some(samples)) => part.copy_from_slice(&samples[offset..offset + n]),
                _ => part.fill(0.0),
            }
            pos += n;
            out = rest;
        }
    }
}

/// Un morceau entier.
impl From<Vec<f32>> for SampleStore {
    fn from(samples: Vec<f32>) -> Self {
        let mut store = Self::default();
        store.extend_from_slice(&samples);
        store.complete = true;
        store
    }
}

#[cfg(test)]
mod tests;
