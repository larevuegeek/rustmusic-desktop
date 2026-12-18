/// Un fichier d'une famille d'albums présente en plusieurs qualités.
#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct VersionRow {
    pub id: String,
    pub path: String,
    pub title: String,
    pub album_id: String,
    pub title_normalized: String,
    pub artist_id: String,
    pub album_dir: String,
    pub version_sound: Option<String>,
    pub version_pick: bool,
    pub disc_number: i64,
    pub track_number: Option<i64>,
    pub duration: f64,
    pub size: i64,
    pub audio_format: String,
    pub bits_per_sample: i64,
    pub sample_rate: i64,
    pub bitrate: i64,
}
