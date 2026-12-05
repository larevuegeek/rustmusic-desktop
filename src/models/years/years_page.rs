#[derive(Default)]
pub struct YearsPage {
    pub library_id: i64,
    pub recent_items: bool,
    pub since: Option<i64>,
}
