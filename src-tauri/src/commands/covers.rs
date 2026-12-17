use std::sync::Mutex;

use base64::{engine::general_purpose::STANDARD, Engine as _};

use crate::config::AppConfig;
use crate::covers::{image_mime, read_cover, save_cover};
use crate::storage::{covers_path, AppStoragePaths};

#[tauri::command]
pub fn api_save_cover(
    paths: tauri::State<'_, Mutex<AppStoragePaths>>,
    config: tauri::State<'_, Mutex<AppConfig>>,
    data_url: String,
) -> Result<String, String> {
    let config = config.lock().map_err(|e| e.to_string())?;
    let paths = paths.lock().map_err(|e| e.to_string())?;
    save_cover(&covers_path(&config, &paths), &data_url)
}

#[tauri::command]
pub fn api_get_cover(
    paths: tauri::State<'_, Mutex<AppStoragePaths>>,
    config: tauri::State<'_, Mutex<AppConfig>>,
    file_name: String,
    thumbnail: Option<bool>,
) -> Result<String, String> {
    let config = config.lock().map_err(|e| e.to_string())?;
    let paths = paths.lock().map_err(|e| e.to_string())?;
    let bytes = read_cover(
        &covers_path(&config, &paths),
        &file_name,
        thumbnail.unwrap_or(false),
    )?;
    let mime = image_mime(&file_name)?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}
