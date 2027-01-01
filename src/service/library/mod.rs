pub mod album_folder;
pub mod album_merge;
pub mod album_owner;
pub mod album_split;
pub mod artist_link_repair;
pub mod artist_split;
pub mod composer;
pub mod cue_check;
pub mod cue_sheets;
pub mod cue_tracks;
pub mod folder_preview;
pub mod genre_index;
pub mod library_service;
pub mod missing_files;
pub mod move_service;
pub mod rating_check;
pub mod relocate;
pub mod remote_folders;
pub mod scan_finish;
pub mod tag_check;
pub mod track_sort_title;

#[cfg(test)]
mod cue_tests;
#[cfg(test)]
mod tests;
