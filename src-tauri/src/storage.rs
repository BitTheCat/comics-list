use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::Connection;
use serde::Serialize;

use crate::config::AppConfig;
use crate::covers::resolve_covers_dir;

pub const DATABASE_FILE_NAME: &str = "comics-list.db";

static SNAPSHOT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct AppStoragePaths {
    pub executable_dir: PathBuf,
    pub app_data_dir: PathBuf,
    pub db_path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageLocations {
    pub db_dir: String,
    pub covers_dir: String,
}

pub fn covers_path(config: &AppConfig, paths: &AppStoragePaths) -> PathBuf {
    resolve_covers_dir(config, &paths.executable_dir, &paths.app_data_dir)
}

pub fn locations(config: &AppConfig, paths: &AppStoragePaths) -> Result<StorageLocations, String> {
    let db_dir = paths
        .db_path
        .parent()
        .ok_or("database path has no parent directory")?;
    Ok(StorageLocations {
        db_dir: db_dir.to_string_lossy().into_owned(),
        covers_dir: covers_path(config, paths).to_string_lossy().into_owned(),
    })
}

pub fn snapshot_database(connection: &Connection, destination: &Path) -> Result<(), String> {
    let file_name = destination
        .file_name()
        .ok_or_else(|| "database path has no filename".to_string())?
        .to_string_lossy();
    let sequence = SNAPSHOT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary_path = destination.with_file_name(format!(
        ".{file_name}.snapshot-{}-{sequence}",
        std::process::id()
    ));
    let temporary_path_string = temporary_path
        .to_str()
        .ok_or_else(|| "database path is not valid UTF-8".to_string())?;
    if temporary_path.exists() {
        return Err("temporary database snapshot already exists".to_string());
    }

    if let Err(error) = connection.execute("VACUUM INTO ?1", [temporary_path_string]) {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!("could not copy database: {error}"));
    }

    let mut destination_created = false;
    let copy_result = (|| {
        let mut input = fs::File::open(&temporary_path)?;
        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(destination)?;
        destination_created = true;
        std::io::copy(&mut input, &mut output)?;
        output.flush()?;
        output.sync_all()
    })();
    let _ = fs::remove_file(&temporary_path);
    if let Err(error) = copy_result {
        if destination_created {
            let _ = fs::remove_file(destination);
        }
        return Err(format!("could not finish database copy: {error}"));
    }
    Ok(())
}

pub fn same_path(left: &Path, right: &Path) -> bool {
    let left = fs::canonicalize(left).unwrap_or_else(|_| left.to_path_buf());
    let right = fs::canonicalize(right).unwrap_or_else(|_| right.to_path_buf());
    left == right
}

pub fn directories_overlap(left: &Path, right: &Path) -> bool {
    let left = fs::canonicalize(left).unwrap_or_else(|_| left.to_path_buf());
    let right = fs::canonicalize(right).unwrap_or_else(|_| right.to_path_buf());
    left.starts_with(&right) || right.starts_with(&left)
}

/// Copies the covers tree without overwriting different files at the destination.
/// Returns the paths it created so a failed migration can roll them back.
pub fn copy_covers_tree(source: &Path, destination: &Path) -> Result<Vec<PathBuf>, String> {
    if !source.exists() || same_path(source, destination) {
        return Ok(Vec::new());
    }

    let source = fs::canonicalize(source).map_err(|e| e.to_string())?;
    let destination = fs::canonicalize(destination).unwrap_or_else(|_| destination.to_path_buf());
    if directories_overlap(&source, &destination) {
        return Err("source and destination cover folders cannot contain one another".to_string());
    }

    let mut created = Vec::new();
    if let Err(error) = copy_directory(&source, &destination, &mut created) {
        remove_created(&created);
        return Err(error);
    }
    Ok(created)
}

pub fn remove_created(paths: &[PathBuf]) {
    for path in paths.iter().rev() {
        if fs::symlink_metadata(path)
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false)
        {
            let _ = fs::remove_dir(path);
        } else {
            let _ = fs::remove_file(path);
        }
    }
}

fn copy_directory(
    source: &Path,
    destination: &Path,
    created: &mut Vec<PathBuf>,
) -> Result<(), String> {
    match fs::symlink_metadata(destination) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(format!(
                "symbolic links are not supported: {}",
                destination.display()
            ));
        }
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(format!("{} is not a directory", destination.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir(destination).map_err(|e| e.to_string())?;
            created.push(destination.to_path_buf());
        }
        Err(error) => return Err(error.to_string()),
    }

    for item in fs::read_dir(source).map_err(|e| e.to_string())? {
        let item = item.map_err(|e| e.to_string())?;
        let source_path = item.path();
        let destination_path = destination.join(item.file_name());
        let item_type = item.file_type().map_err(|e| e.to_string())?;

        if item_type.is_symlink() {
            return Err(format!(
                "symbolic links are not supported: {}",
                source_path.display()
            ));
        }
        if item_type.is_dir() {
            copy_directory(&source_path, &destination_path, created)?;
            continue;
        }
        if !item_type.is_file() {
            return Err(format!(
                "unsupported file in covers folder: {}",
                source_path.display()
            ));
        }

        match fs::symlink_metadata(&destination_path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(format!(
                    "symbolic links are not supported: {}",
                    destination_path.display()
                ));
            }
            Ok(metadata) if metadata.is_file() => {
                if fs::read(&source_path).map_err(|e| e.to_string())?
                    != fs::read(&destination_path).map_err(|e| e.to_string())?
                {
                    return Err(format!(
                        "destination already contains a different file: {}",
                        destination_path.display()
                    ));
                }
                continue;
            }
            Ok(_) => {
                return Err(format!(
                    "{} is not a regular file",
                    destination_path.display()
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }

        let mut output = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&destination_path)
            .map_err(|e| e.to_string())?;
        let mut input = fs::File::open(&source_path).map_err(|e| e.to_string())?;
        if let Err(error) = std::io::copy(&mut input, &mut output)
            .and_then(|_| output.flush())
            .and_then(|_| output.sync_all())
        {
            let _ = fs::remove_file(&destination_path);
            return Err(error.to_string());
        }
        created.push(destination_path);
    }
    Ok(())
}
