pub(crate) mod tag_batch_editor;
pub(crate) mod tag_clean;
pub(crate) mod tag_editor;
pub(crate) mod tag_fix;
pub(crate) mod tag_history;
pub(crate) mod tag_lookup;
pub(crate) mod tag_rename;
pub(crate) mod tag_source;
pub(crate) mod tag_source_view;
pub(crate) mod tag_workshop;
pub(crate) mod tag_audit;
pub(crate) mod workshop_rail;
pub(crate) mod workshop_suggest;
#[cfg(test)]
mod tests;

pub(crate) use tag_clean::*;
pub(crate) use tag_editor::*;
pub(crate) use tag_fix::*;
pub(crate) use tag_lookup::*;
pub(crate) use tag_rename::*;
pub(crate) use tag_source::*;
pub(crate) use tag_source_view::*;
pub(crate) use tag_workshop::*;
