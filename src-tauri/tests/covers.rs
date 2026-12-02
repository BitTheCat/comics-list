use std::path::{Path, PathBuf};

use comics_list_tauri::config::AppConfig;
use comics_list_tauri::covers::{resolve_covers_dir, save_cover};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("comics-list-covers-test-{}", name));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// A 2x2 PNG, encoded as a data URL (small, valid, decodable).
fn png_data_url() -> String {
    // 1x1 red PNG
    const PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    format!("data:image/png;base64,{}", PNG_B64)
}

#[test]
fn resolve_covers_dir_prefers_explicit_path() {
    let config = AppConfig {
        covers_dir: Some("/custom/covers".to_string()),
        ..Default::default()
    };

    let dir = resolve_covers_dir(&config, Path::new("/exe"), Path::new("/appdata"));

    assert_eq!(dir, PathBuf::from("/custom/covers"));
}

#[test]
fn resolve_covers_dir_portable_uses_exe_dir() {
    let config = AppConfig {
        portable: true,
        ..Default::default()
    };

    let dir = resolve_covers_dir(&config, Path::new("/exe"), Path::new("/appdata"));

    assert_eq!(dir, Path::new("/exe").join("covers"));
}

#[test]
fn resolve_covers_dir_non_portable_uses_app_data_dir() {
    let config = AppConfig {
        portable: false,
        ..Default::default()
    };

    let dir = resolve_covers_dir(&config, Path::new("/exe"), Path::new("/appdata"));

    assert_eq!(dir, Path::new("/appdata").join("covers"));
}

#[test]
fn save_cover_writes_hash_named_file_and_thumbnail() {
    let dir = temp_dir("save");
    let covers = dir.join("covers");

    let name = save_cover(&covers, &png_data_url()).expect("save cover");

    assert!(name.ends_with(".png"), "got {name}");
    let file = covers.join(&name);
    assert!(file.exists(), "cover file should exist");
    assert!(
        covers.join("thumbs").join(&name).exists(),
        "thumbnail should exist"
    );
}

#[test]
fn save_cover_is_content_addressed() {
    let dir = temp_dir("dedup");
    let covers = dir.join("covers");
    let data_url = png_data_url();

    let first = save_cover(&covers, &data_url).expect("first save");
    let second = save_cover(&covers, &data_url).expect("second save");

    assert_eq!(first, second, "same content must map to the same file");
}

#[test]
fn save_cover_rejects_non_data_url() {
    let dir = temp_dir("reject-url");
    let covers = dir.join("covers");

    assert!(save_cover(&covers, "https://example.com/a.png").is_err());
    assert!(save_cover(&covers, "/tmp/a.png").is_err());
    assert!(save_cover(&covers, "").is_err());
}

#[test]
fn save_cover_rejects_non_image_data_url() {
    let dir = temp_dir("reject-mime");
    let covers = dir.join("covers");
    let text_url = "data:text/plain;base64,aGVsbG8=";

    assert!(save_cover(&covers, text_url).is_err());
}

#[test]
fn save_cover_rejects_invalid_base64() {
    let dir = temp_dir("reject-b64");
    let covers = dir.join("covers");

    assert!(save_cover(&covers, "data:image/png;base64,!!!not-base64!!!").is_err());
}
