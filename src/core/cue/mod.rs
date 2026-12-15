//! Feuilles CUE : un album en un seul fichier audio, découpé en pistes virtuelles
//! (`album.flac#cue/3`). Ni base ni interface : copiable tel quel dans rustmusic-server.

pub mod model;
pub mod passage;
pub mod resolve;
pub mod sheet;
pub mod virtual_path;

#[cfg(test)]
mod tests;
