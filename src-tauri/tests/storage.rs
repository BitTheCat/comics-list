use std::path::PathBuf;

use comics_list_tauri::storage::{copy_covers_tree, snapshot_database};
use rusqlite::Connection;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "comics-list-storage-test-{}-{}",
        name,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn snapshot_database_copies_committed_data() {
    let dir = temp_dir("database");
    let destination = dir.join("comics-list.db");
    let connection = Connection::open_in_memory().expect("open source database");
    connection
        .execute_batch("CREATE TABLE entries (id INTEGER PRIMARY KEY, title TEXT);")
        .expect("create source table");
    connection
        .execute("INSERT INTO entries (title) VALUES (?1)", ["Spawn"])
        .expect("insert source row");

    snapshot_database(&connection, &destination).expect("copy database snapshot");

    let copied = Connection::open(destination).expect("open copied database");
    let title: String = copied
        .query_row("SELECT title FROM entries WHERE id = 1", [], |row| {
            row.get(0)
        })
        .expect("read copied row");
    assert_eq!(title, "Spawn");
}

#[test]
fn copy_covers_tree_preserves_thumbnails() {
    let dir = temp_dir("covers");
    let source = dir.join("source");
    let destination = dir.join("destination");
    std::fs::create_dir_all(source.join("thumbs")).expect("create source folders");
    std::fs::write(source.join("abc.png"), b"cover").expect("write cover");
    std::fs::write(source.join("thumbs").join("abc.png"), b"thumbnail").expect("write thumbnail");

    copy_covers_tree(&source, &destination).expect("copy covers");

    assert_eq!(
        std::fs::read(destination.join("abc.png")).unwrap(),
        b"cover"
    );
    assert_eq!(
        std::fs::read(destination.join("thumbs").join("abc.png")).unwrap(),
        b"thumbnail"
    );
}

#[test]
fn copy_covers_tree_does_not_overwrite_conflicting_files() {
    let dir = temp_dir("conflict");
    let source = dir.join("source");
    let destination = dir.join("destination");
    std::fs::create_dir_all(&source).expect("create source folder");
    std::fs::create_dir_all(&destination).expect("create destination folder");
    std::fs::write(source.join("abc.png"), b"new cover").expect("write source cover");
    std::fs::write(destination.join("abc.png"), b"different cover")
        .expect("write conflicting cover");

    assert!(copy_covers_tree(&source, &destination).is_err());
    assert_eq!(
        std::fs::read(destination.join("abc.png")).unwrap(),
        b"different cover"
    );
}
