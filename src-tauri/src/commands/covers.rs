use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::{engine::general_purpose::STANDARD, Engine as _};

use crate::config::AppConfig;
use crate::covers::{image_mime, read_cover, resolve_covers_dir, save_cover};

fn covers_dir(config: &AppConfig, app_dir: &Path) -> Result<PathBuf, String> {
    let exe_dir = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .ok_or("failed to get parent directory of executable")?
        .to_path_buf();
    Ok(resolve_covers_dir(config, &exe_dir, app_dir))
}

#[tauri::command]
pub fn api_save_cover(
    app_dir: tauri::State<'_, PathBuf>,
    config: tauri::State<'_, Mutex<AppConfig>>,
    data_url: String,
) -> Result<String, String> {
    let config = config.lock().map_err(|e| e.to_string())?;
    save_cover(&covers_dir(&config, &app_dir)?, &data_url)
}

#[tauri::command]
pub fn api_get_cover(
    app_dir: tauri::State<'_, PathBuf>,
    config: tauri::State<'_, Mutex<AppConfig>>,
    file_name: String,
    thumbnail: Option<bool>,
) -> Result<String, String> {
    let config = config.lock().map_err(|e| e.to_string())?;
    let bytes = read_cover(
        &covers_dir(&config, &app_dir)?,
        &file_name,
        thumbnail.unwrap_or(false),
    )?;
    let mime = image_mime(&file_name)?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}
