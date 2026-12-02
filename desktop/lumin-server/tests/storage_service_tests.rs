use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use lumin_server::settings::{Settings, SettingsService};
use lumin_server::storage::{Area, StorageService};

struct Fixture {
    _dir: tempfile::TempDir,
    settings: Arc<SettingsService>,
    storage: Arc<StorageService>,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let settings = Arc::new(SettingsService::new(Some(
            dir.path().join("config").join("settings.json"),
        )));
        settings.load();
        let mut value = Settings::default();
        value.storage_root = dir.path().join("storage").to_string_lossy().to_string();
        settings.save(&value).unwrap();

        let storage = Arc::new(StorageService::new(settings.clone()));
        Self {
            _dir: dir,
            settings,
            storage,
        }
    }

    fn public_root(&self) -> PathBuf {
        self.settings.current().public_root_path()
    }

    fn create_file(&self, relative: &str, content: &str) -> PathBuf {
        let full = self
            .public_root()
            .join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full, content).unwrap();
        full
    }

    fn create_temp(&self) -> PathBuf {
        let temp = self.storage.temp_root().join(format!("{}.part", uuid_like()));
        fs::create_dir_all(self.storage.temp_root()).unwrap();
        fs::write(&temp, "data").unwrap();
        temp
    }
}

fn uuid_like() -> String {
    lumin_server::auth::random_hex(32)
}

#[test]
fn list_contains_default_upload_folder() {
    let fixture = Fixture::new();
    let listing = fixture.storage.list(None, Area::Public, None).unwrap();
    assert!(listing
        .entries
        .iter()
        .any(|entry| entry.is_directory && entry.name == "上传"));
}

#[test]
fn list_hides_dot_files() {
    let fixture = Fixture::new();
    fixture.create_file(".hidden", "x");
    fixture.create_file("visible.txt", "x");

    let listing = fixture.storage.list(None, Area::Public, None).unwrap();
    assert!(!listing
        .entries
        .iter()
        .any(|entry| entry.name.starts_with('.')));
    assert!(listing
        .entries
        .iter()
        .any(|entry| entry.name == "visible.txt"));
}

#[test]
fn list_missing_directory_throws_404() {
    let fixture = Fixture::new();
    let error = fixture
        .storage
        .list(Some("nope"), Area::Public, None)
        .unwrap_err();
    assert_eq!(404, error.status);
}

#[test]
fn create_folder_and_reject_duplicate() {
    let fixture = Fixture::new();
    let entry = fixture
        .storage
        .create_folder(None, "资料", Area::Public, None)
        .unwrap();
    assert!(entry.is_directory);

    let error = fixture
        .storage
        .create_folder(None, "资料", Area::Public, None)
        .unwrap_err();
    assert_eq!(409, error.status);
}

#[test]
fn create_folder_rejects_invalid_name() {
    let fixture = Fixture::new();
    assert!(fixture
        .storage
        .create_folder(None, "..", Area::Public, None)
        .is_err());
    assert!(fixture
        .storage
        .create_folder(None, ".secret", Area::Public, None)
        .is_err());
    assert!(fixture
        .storage
        .create_folder(None, "CON", Area::Public, None)
        .is_err());
}

#[test]
fn rename_works() {
    let fixture = Fixture::new();
    fixture.create_file("a.txt", "data");

    let renamed = fixture
        .storage
        .rename(Some("a.txt"), "b.txt", Area::Public, None)
        .unwrap();
    assert_eq!("b.txt", renamed.path);
    assert!(fixture
        .storage
        .get_file(Some("a.txt"), Area::Public, None)
        .is_err());
}

#[test]
fn rename_root_rejected() {
    let fixture = Fixture::new();
    let error = fixture
        .storage
        .rename(None, "x", Area::Public, None)
        .unwrap_err();
    assert_eq!(400, error.status);
}

#[test]
fn move_into_own_subdirectory_rejected() {
    let fixture = Fixture::new();
    fixture
        .storage
        .create_folder(None, "parent", Area::Public, None)
        .unwrap();
    fixture
        .storage
        .create_folder(Some("parent"), "child", Area::Public, None)
        .unwrap();

    let error = fixture
        .storage
        .move_item(Some("parent"), Some("parent/child"), Area::Public, None)
        .unwrap_err();
    assert_eq!(400, error.status);
}

#[test]
fn trash_soft_deletes_and_lists() {
    let fixture = Fixture::new();
    fixture.create_file("上传/doomed.txt", "bye");

    let item = fixture
        .storage
        .trash(Some("上传/doomed.txt"), Area::Public, None, "admin")
        .unwrap();
    assert!(!fixture.public_root().join("上传").join("doomed.txt").exists());
    assert!(fixture
        .storage
        .list_trash()
        .iter()
        .any(|entry| entry.id == item.id && entry.original_path == "上传/doomed.txt"));
}

#[test]
fn trash_root_rejected() {
    let fixture = Fixture::new();
    let error = fixture
        .storage
        .trash(Some(""), Area::Public, None, "admin")
        .unwrap_err();
    assert_eq!(400, error.status);
}

#[test]
fn restore_recovers_file() {
    let fixture = Fixture::new();
    fixture.create_file("上传/note.txt", "hello");
    let item = fixture
        .storage
        .trash(Some("上传/note.txt"), Area::Public, None, "admin")
        .unwrap();

    let restored = fixture.storage.restore(&item.id).unwrap();
    assert_eq!("上传/note.txt", restored);
    assert_eq!(
        "hello",
        fs::read_to_string(fixture.public_root().join("上传").join("note.txt")).unwrap()
    );
    assert!(!fixture
        .storage
        .list_trash()
        .iter()
        .any(|entry| entry.id == item.id));
}

#[test]
fn restore_renames_on_conflict() {
    let fixture = Fixture::new();
    fixture.create_file("上传/note.txt", "old");
    let item = fixture
        .storage
        .trash(Some("上传/note.txt"), Area::Public, None, "admin")
        .unwrap();
    fixture.create_file("上传/note.txt", "new");

    let restored = fixture.storage.restore(&item.id).unwrap();
    assert_eq!("上传/note (1).txt", restored);
}

#[test]
fn purge_removes_trash_item() {
    let fixture = Fixture::new();
    fixture.create_file("上传/gone.txt", "x");
    let item = fixture
        .storage
        .trash(Some("上传/gone.txt"), Area::Public, None, "admin")
        .unwrap();
    fixture.storage.purge(&item.id).unwrap();
    assert!(!fixture
        .storage
        .list_trash()
        .iter()
        .any(|entry| entry.id == item.id));
}

#[test]
fn trash_rejects_invalid_id() {
    let fixture = Fixture::new();
    assert!(fixture.storage.restore("../..").is_err());
    assert!(fixture.storage.purge("a/b").is_err());
}

#[test]
fn commit_upload_auto_renames_on_conflict() {
    let fixture = Fixture::new();
    fixture.create_file("上传/dup.txt", "first");

    let temp = fixture.create_temp();
    let entry = fixture
        .storage
        .commit_upload(Some("上传"), &temp, "dup.txt", Area::Public, None)
        .unwrap();
    assert_eq!("dup (1).txt", entry.name);
    assert!(!temp.exists());
}

#[test]
fn commit_upload_sanitizes_traversal_name() {
    let fixture = Fixture::new();
    let temp = fixture.create_temp();

    let entry = fixture
        .storage
        .commit_upload(
            Some("上传"),
            &temp,
            r"..\..\evil.txt",
            Area::Public,
            None,
        )
        .unwrap();
    assert_eq!("evil.txt", entry.name);
    assert!(fixture
        .public_root()
        .join("上传")
        .join("evil.txt")
        .exists());
}

#[test]
fn commit_upload_missing_temp_throws() {
    let fixture = Fixture::new();
    let error = fixture
        .storage
        .commit_upload(
            Some("上传"),
            PathBuf::from(r"C:\no\such.part").as_path(),
            "a.txt",
            Area::Public,
            None,
        )
        .unwrap_err();
    assert_eq!(400, error.status);
}

#[test]
fn get_file_rejects_directory_and_missing() {
    let fixture = Fixture::new();

    let dir_error = fixture
        .storage
        .get_file(Some("上传"), Area::Public, None)
        .unwrap_err();
    assert_eq!(400, dir_error.status);

    let missing_error = fixture
        .storage
        .get_file(Some("nope.txt"), Area::Public, None)
        .unwrap_err();
    assert_eq!(404, missing_error.status);
}

#[test]
fn collect_files_for_zip_recurses_and_skips_hidden() {
    let fixture = Fixture::new();
    fixture.create_file("上传/a.txt", "x");
    fixture.create_file("上传/sub/b.txt", "x");
    fixture.create_file("上传/.secret.txt", "x");

    let files = fixture
        .storage
        .collect_files_for_zip(&["上传".to_string()], Area::Public, None)
        .unwrap();
    assert_eq!(2, files.len());
    assert!(files.iter().any(|(relative, _)| relative == "上传/a.txt"));
    assert!(files
        .iter()
        .any(|(relative, _)| relative == "上传/sub/b.txt"));
}
