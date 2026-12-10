/// Les champs de saisie des pages : `Msg::Input(field, text)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    TracksSearch,
    AlbumsSearch,
    /// Recherche dans la liste des genres d'un panneau Filtres.
    FilterGenres,
    ArtistsSearch,
    GenresSearch,
    PlaylistsSearch,
    PageSearch,
}
