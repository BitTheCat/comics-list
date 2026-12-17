use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct UpdateStorageLocationsPayload {
    pub db_dir: Option<String>,
    pub covers_dir: Option<String>,
    pub move_existing: bool,
}
