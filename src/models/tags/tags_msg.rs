#[derive(Debug, Clone, PartialEq)]
pub enum TagsMsg {
    Pick(String),
    Toggle(String),
    ToggleAll,
    Edit(String, usize),
    Draft(String),
    Commit,
    /// Touche dans la case ; proposition choisie (fichier, champ, valeur) ; liste fermée ;
    /// colonne remplie.
    CellKey(karbon_ui::ui::runtime::Key),
    Suggest(String, usize, String),
    SuggestClose,
    FillColumn,
    Sort(usize),
    /// Menu ouvert : « tags », « files », « issues », « columns », ou « col:<n> ».
    Menu(Option<String>),
    Column(usize),
    /// Action de colonne : 0 recopier, 1 majuscules, 2 effacer, 3 masquer.
    ColumnAction(usize, u8),
    OnlyIssues,
    Panel,
    Undo,
    RevertAll,
    Write,
    /// Panneau : saisie d'un champ, puis application à la sélection.
    InspectorDraft(usize, String),
    InspectorApply(usize),
    Revert(usize),
    Genre(String),
    Number,
    /// Pochette choisie sur le disque pour la sélection (#124).
    PickCover,
    FillAlbumArtist,
    Leave,
    /// Inventaire : ouvrir une catégorie, relancer l'analyse.
    AuditPick(usize),
    AuditRefresh,
    /// Montrer la sélection ; replier ou ouvrir le volet ; vider la sélection ; y verser
    /// les fichiers cochés de la catégorie ; y verser un album à revoir.
    Basket,
    Rail,
    Clear,
    AddToBasket,
    AddAlbum(String),
    /// Recherche de la sélection : ouverte, saisie, touche, résultat ajouté, fermée.
    SearchOpen,
    SearchInput(String),
    SearchKey(karbon_ui::ui::runtime::Key),
    SearchAdd(usize),
    SearchClose,
    KeepEditing,
    NoticeEnd(u64),
    /// Éléments à bâtir, demandés par la grille fenêtrée (`onrange`).
    Range(std::ops::Range<usize>),
    /// Nettoyage appliqué : n valeurs (`workshop.cleaned`).
    Cleaned(usize),
    /// Complété en ligne : valeurs, fichiers (`workshop.completed`).
    Completed(usize, usize),
}
