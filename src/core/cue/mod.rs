//! Feuilles CUE : un album en un seul fichier audio, découpé en pistes virtuelles
//! (`album.flac#cue/3`). Ni base ni interface.

pub mod model;
pub mod passage;
pub mod passage_file;
pub mod resolve;
pub mod sheet;
pub mod virtual_path;

#[cfg(test)]
mod tests;
