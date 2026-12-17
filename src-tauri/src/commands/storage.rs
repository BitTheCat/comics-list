use std::fs;
use std::sync::Mutex;

use rusqlite::Connection;

use crate::config::{config_path, resolve_db_path, save_config, validate_storage_dir, AppConfig};
use crate::covers::resolve_covers_dir;
use crate::db::init_db;
use crate::models::storage::UpdateStorageLocationsPayload;
use crate::storage::{
    copy_covers_tree, directories_overlap, locations, remove_created, same_path, snapshot_database,
    AppStoragePaths, StorageLocations, DATABASE_FILE_NAME,
};

#[tauri::command]
pub fn api_get_storage_locations(
    config: tauri::State<'_, Mutex<AppConfig>>,
    paths: tauri::State<'_, Mutex<AppStoragePaths>>,
) -> Result<StorageLocations, String> {
    let config = config.lock().map_err(|e| e.to_string())?;
    let paths = paths.lock().map_err(|e| e.to_string())?;
    locations(&config, &paths)
}

#[tauri::command]
pub fn api_update_storage_locations(
    config: tauri::State<'_, Mutex<AppConfig>>,
    paths: tauri::State<'_, Mutex<AppStoragePaths>>,
    connection: tauri::State<'_, Mutex<Connection>>,
    payload: UpdateStorageLocationsPayload,
) -> Result<StorageLocations, String> {
    if let Some(dir) = &payload.db_dir {
        validate_storage_dir(dir)?;
    }
    if let Some(dir) = &payload.covers_dir {
        validate_storage_dir(dir)?;
    }

    let mut config = config.lock().map_err(|e| e.to_string())?;
    let mut paths = paths.lock().map_err(|e| e.to_string())?;
    let mut connection = connection.lock().map_err(|e| e.to_string())?;

    let mut updated = config.clone();
    updated.db_path = payload.db_dir.as_ref().map(|dir| {
        std::path::Path::new(dir)
            .join(DATABASE_FILE_NAME)
            .to_string_lossy()
            .into_owned()
    });
    updated.covers_dir = payload.covers_dir.clone();
    updated.validate()?;

    let destination_db = resolve_db_path(&updated, &paths.executable_dir, &paths.app_data_dir);
    let source_covers = resolve_covers_dir(&config, &paths.executable_dir, &paths.app_data_dir);
    let destination_covers =
        resolve_covers_dir(&updated, &paths.executable_dir, &paths.app_data_dir);
    let db_is_same = same_path(&paths.db_path, &destination_db);
    let covers_are_same = same_path(&source_covers, &destination_covers);

    if !db_is_same && destination_db.exists() {
        return Err(format!(
            "database already exists at {}",
            destination_db.display()
        ));
    }
    if !covers_are_same && directories_overlap(&source_covers, &destination_covers) {
        return Err("source and destination cover folders cannot contain one another".to_string());
    }

    let mut created_db = false;
    let mut copied_cover_paths = Vec::new();
    let migration = (|| -> Result<Option<Connection>, String> {
        let replacement_connection = if db_is_same {
            None
        } else {
            let parent = destination_db
                .parent()
                .ok_or("database path has no parent directory")?;
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;

            if payload.move_existing {
                // VACUUM INTO copies a consistent SQLite snapshot, including committed data.
                snapshot_database(&connection, &destination_db)?;
                created_db = true;
            } else {
                fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&destination_db)
                    .map_err(|e| e.to_string())?;
                created_db = true;
            }
            Some(init_db(&destination_db)?)
        };

        if payload.move_existing && !covers_are_same {
            copied_cover_paths = copy_covers_tree(&source_covers, &destination_covers)?;
        }
        fs::create_dir_all(&destination_covers).map_err(|e| e.to_string())?;

        save_config(&config_path()?, &updated).map_err(|e| format!("config save error: {e}"))?;
        Ok(replacement_connection)
    })();

    let replacement_connection = match migration {
        Ok(connection) => connection,
        Err(error) => {
            remove_created(&copied_cover_paths);
            if created_db {
                let _ = fs::remove_file(&destination_db);
            }
            return Err(error);
        }
    };

    if let Some(replacement_connection) = replacement_connection {
        *connection = replacement_connection;
    }
    paths.db_path = destination_db;
    *config = updated;

    locations(&config, &paths)
}
