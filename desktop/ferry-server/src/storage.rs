use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};

use crate::mime;
use crate::settings::SettingsService;
use crate::storage_path::{self, PathResult};

#[derive(Debug, Clone)]
pub struct StorageError {
    pub message: String,
    pub status: u16,
}

impl StorageError {
    pub fn new(message: impl Into<String>, status: u16) -> Self {
        Self {
            message: message.into(),
            status,
        }
    }
}

impl std::fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.message)
    }
}

impl std::error::Error for StorageError {}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
    pub size: i64,
    pub modified: DateTime<Utc>,
    pub mime: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<FileEntry>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashItem {
    pub id: String,
    pub original_path: String,
    pub is_directory: bool,
    pub size: i64,
    pub deleted_at: DateTime<Local>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub used_bytes: i64,
    pub free_bytes: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrashMeta {
    id: String,
    original_path: String,
    is_directory: bool,
    deleted_at: DateTime<Local>,
}

#[derive(Default)]
struct UsageCache {
    measured_at: Option<Instant>,
    used_bytes: i64,
}

pub struct StorageService {
    settings: Arc<SettingsService>,
    usage: Mutex<UsageCache>,
}

#[derive(Debug)]
pub struct ResolvedFile {
    pub entry: FileEntry,
    pub full_path: PathBuf,
}

impl StorageService {
    pub fn new(settings: Arc<SettingsService>) -> Self {
        Self {
            settings,
            usage: Mutex::new(UsageCache::default()),
        }
    }

    pub fn current(&self) -> crate::settings::Settings {
        self.settings.current()
    }

    fn root(&self) -> PathBuf {
        self.settings.current().public_root_path()
    }

    pub fn trash_root(&self) -> PathBuf {
        PathBuf::from(&self.settings.current().storage_root)
            .join(".Ferry")
            .join("trash")
    }

    pub fn temp_root(&self) -> PathBuf {
        PathBuf::from(&self.settings.current().storage_root)
            .join(".Ferry")
            .join("tmp")
    }

    pub fn list(&self, relative: Option<&str>) -> Result<Listing, StorageError> {
        let resolved = self.resolve_or_err(relative)?;
        if !resolved.full_path.is_dir() {
            return Err(StorageError::new("目录不存在", 404));
        }

        let mut entries = Vec::new();
        for item in fs::read_dir(&resolved.full_path)
            .map_err(|_| StorageError::new("目录不存在", 404))?
            .flatten()
        {
            let name = item.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }

            let Ok(file_type) = item.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }

            let child_path = join_relative(&resolved.relative_path, &name);
            if file_type.is_dir() {
                let metadata = match item.metadata() {
                    Ok(metadata) => metadata,
                    Err(_) => continue,
                };
                entries.push(FileEntry {
                    name,
                    path: child_path,
                    is_directory: true,
                    size: 0,
                    modified: modified_of(&metadata),
                    mime: String::new(),
                });
            } else {
                let metadata = match item.metadata() {
                    Ok(metadata) => metadata,
                    Err(_) => continue,
                };
                entries.push(FileEntry {
                    name: name.clone(),
                    path: child_path,
                    is_directory: false,
                    size: metadata.len() as i64,
                    modified: modified_of(&metadata),
                    mime: mime::for_name(&name).to_string(),
                });
            }
        }

        entries.sort_by(|left, right| {
            if left.is_directory != right.is_directory {
                return if left.is_directory {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                };
            }
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
        });

        Ok(Listing {
            path: resolved.relative_path.clone(),
            parent: parent_of(&resolved.relative_path),
            entries,
        })
    }

    pub fn get_file(&self, relative: Option<&str>) -> Result<ResolvedFile, StorageError> {
        let resolved = self.resolve_or_err(relative)?;
        if resolved.full_path.is_dir() {
            return Err(StorageError::new("目标是目录", 400));
        }

        let metadata = fs::symlink_metadata(&resolved.full_path)
            .map_err(|_| StorageError::new("文件不存在", 404))?;
        if metadata.file_type().is_symlink() {
            return Err(StorageError::new("不允许访问符号链接", 403));
        }
        if !metadata.is_file() {
            return Err(StorageError::new("文件不存在", 404));
        }

        let name = Path::new(&resolved.full_path)
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();

        Ok(ResolvedFile {
            entry: FileEntry {
                name: name.clone(),
                path: resolved.relative_path.clone(),
                is_directory: false,
                size: metadata.len() as i64,
                modified: modified_of(&metadata),
                mime: mime::for_name(&name).to_string(),
            },
            full_path: resolved.full_path,
        })
    }

    pub fn create_folder(
        &self,
        parent_relative: Option<&str>,
        name: &str,
    ) -> Result<FileEntry, StorageError> {
        let parent = self.resolve_or_err(parent_relative)?;
        if !parent.full_path.is_dir() {
            return Err(StorageError::new("上级目录不存在", 404));
        }

        if let Some(error) = storage_path::validate_segment(name) {
            return Err(StorageError::new(error, 400));
        }

        let target = parent.full_path.join(name);
        if target.exists() {
            return Err(StorageError::new("同名文件或目录已存在", 409));
        }

        fs::create_dir(&target)
            .map_err(|error| StorageError::new(format!("创建目录失败：{error}"), 500))?;

        let metadata = fs::metadata(&target)
            .map_err(|error| StorageError::new(format!("创建目录失败：{error}"), 500))?;

        Ok(FileEntry {
            name: name.to_string(),
            path: join_relative(&parent.relative_path, name),
            is_directory: true,
            size: 0,
            modified: modified_of(&metadata),
            mime: String::new(),
        })
    }

    pub fn rename(&self, relative: Option<&str>, new_name: &str) -> Result<FileEntry, StorageError> {
        let source = self.resolve_or_err(relative)?;
        if source.relative_path.is_empty() {
            return Err(StorageError::new("不能重命名根目录", 400));
        }

        if let Some(error) = storage_path::validate_segment(new_name) {
            return Err(StorageError::new(error, 400));
        }

        let info = existing_info(&source.full_path)?;
        if info.is_symlink {
            return Err(StorageError::new("不允许操作符号链接", 403));
        }

        let parent_dir = source
            .full_path
            .parent()
            .ok_or_else(|| StorageError::new("不能重命名根目录", 400))?;
        let target = parent_dir.join(new_name);
        if target.exists() {
            return Err(StorageError::new("同名文件或目录已存在", 409));
        }

        fs::rename(&source.full_path, &target)
            .map_err(|error| StorageError::new(format!("重命名失败：{error}"), 500))?;

        let parent = parent_of(&source.relative_path).unwrap_or_default();
        entry_of_path(&target, &join_relative(&parent, new_name))
    }

    pub fn move_item(
        &self,
        relative: Option<&str>,
        target_directory: Option<&str>,
    ) -> Result<FileEntry, StorageError> {
        let source = self.resolve_or_err(relative)?;
        if source.relative_path.is_empty() {
            return Err(StorageError::new("不能移动根目录", 400));
        }

        let target = self.resolve_or_err(target_directory)?;
        if !target.full_path.is_dir() {
            return Err(StorageError::new("目标目录不存在", 404));
        }

        let info = existing_info(&source.full_path)?;
        if info.is_symlink {
            return Err(StorageError::new("不允许操作符号链接", 403));
        }

        if info.is_directory && storage_path::is_within_root(&source.full_path, &target.full_path) {
            return Err(StorageError::new("不能移动到自身或子目录", 400));
        }

        let name = source
            .full_path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_default();
        let destination = target.full_path.join(&name);
        if destination.exists() {
            return Err(StorageError::new("目标目录已存在同名项", 409));
        }

        fs::rename(&source.full_path, &destination)
            .map_err(|error| StorageError::new(format!("移动失败：{error}"), 500))?;

        entry_of_path(&destination, &join_relative(&target.relative_path, &name))
    }

    pub fn trash(&self, relative: Option<&str>) -> Result<TrashItem, StorageError> {
        let source = self.resolve_or_err(relative)?;
        if source.relative_path.is_empty() {
            return Err(StorageError::new("不能删除根目录", 400));
        }

        let info = existing_info(&source.full_path)?;
        if info.is_symlink {
            return Err(StorageError::new("不允许操作符号链接", 403));
        }

        let deleted_at = Local::now();
        let id = format!(
            "{}_{}",
            deleted_at.format("%Y%m%d_%H%M%S"),
            crate::auth::random_hex(8)
        );
        let item_directory = self.trash_root().join(&id);
        fs::create_dir_all(&item_directory)
            .map_err(|error| StorageError::new(format!("删除失败：{error}"), 500))?;

        let meta = TrashMeta {
            id: id.clone(),
            original_path: source.relative_path.clone(),
            is_directory: info.is_directory,
            deleted_at,
        };

        let result = (|| -> io::Result<()> {
            fs::write(
                item_directory.join("meta.json"),
                serde_json::to_vec(&meta)?,
            )?;
            fs::rename(&source.full_path, item_directory.join("data"))?;
            Ok(())
        })();

        if let Err(error) = result {
            let _ = fs::remove_dir_all(&item_directory);
            return Err(StorageError::new(format!("删除失败：{error}"), 500));
        }

        self.invalidate_usage();
        Ok(TrashItem {
            id,
            original_path: source.relative_path,
            is_directory: meta.is_directory,
            size: info.size,
            deleted_at,
        })
    }

    pub fn list_trash(&self) -> Vec<TrashItem> {
        let mut items = Vec::new();
        let Ok(directory) = fs::read_dir(self.trash_root()) else {
            return items;
        };

        for item in directory.flatten() {
            let path = item.path();
            if !path.is_dir() {
                continue;
            }

            let Some(meta) = read_meta(&path) else {
                continue;
            };
            let data = path.join("data");
            let size = fs::metadata(&data)
                .map(|metadata| if metadata.is_file() { metadata.len() as i64 } else { 0 })
                .unwrap_or(0);

            items.push(TrashItem {
                id: meta.id,
                original_path: meta.original_path,
                is_directory: meta.is_directory,
                size,
                deleted_at: meta.deleted_at,
            });
        }

        items.sort_by(|left, right| right.deleted_at.cmp(&left.deleted_at));
        items
    }

    pub fn restore(&self, id: &str) -> Result<String, StorageError> {
        let directory = self.trash_directory(id)?;
        let Some(meta) = read_meta(&directory) else {
            return Err(StorageError::new("回收站项目不存在", 404));
        };

        let original = storage_path::resolve(&self.root(), Some(&meta.original_path))
            .map_err(|error| StorageError::new(error, 400))?;
        if original.relative_path.is_empty() {
            return Err(StorageError::new("原始路径无效", 400));
        }

        let data = directory.join("data");
        if !data.exists() {
            return Err(StorageError::new("回收站数据缺失", 404));
        }

        if let Some(parent) = original.full_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| StorageError::new(format!("恢复失败：{error}"), 500))?;
        }

        let destination = storage_path::make_unique(&original.full_path);
        let _ = existing_info(&data)?;
        fs::rename(&data, &destination)
            .map_err(|error| StorageError::new(format!("恢复失败：{error}"), 500))?;
        let _ = fs::remove_dir_all(&directory);
        self.invalidate_usage();

        let root_text = self.root().to_string_lossy().to_string();
        let path_text = destination.to_string_lossy().to_string();
        Ok(path_text
            .strip_prefix(&root_text)
            .unwrap_or(&path_text)
            .trim_start_matches(['\\', '/'])
            .replace('\\', "/"))
    }

    pub fn purge(&self, id: &str) -> Result<(), StorageError> {
        let directory = self.trash_directory(id)?;
        if !directory.is_dir() {
            return Err(StorageError::new("回收站项目不存在", 404));
        }

        fs::remove_dir_all(&directory)
            .map_err(|error| StorageError::new(format!("删除失败：{error}"), 500))?;
        self.invalidate_usage();
        Ok(())
    }

    pub fn commit_upload(
        &self,
        directory_relative: Option<&str>,
        temp_file: &Path,
        raw_file_name: &str,
    ) -> Result<FileEntry, StorageError> {
        if !temp_file.is_file() {
            return Err(StorageError::new("上传数据不完整", 400));
        }

        let directory = self.resolve_or_err(directory_relative)?;
        if !directory.full_path.is_dir() {
            return Err(StorageError::new("上传目录不存在", 404));
        }

        let name = sanitize_file_name(raw_file_name)?;
        let target = storage_path::make_unique(&directory.full_path.join(&name));
        fs::rename(temp_file, &target)
            .map_err(|error| StorageError::new(format!("上传失败：{error}"), 500))?;

        let metadata = fs::metadata(&target)
            .map_err(|error| StorageError::new(format!("上传失败：{error}"), 500))?;
        self.invalidate_usage();

        Ok(FileEntry {
            name: target
                .file_name()
                .map(|value| value.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: join_relative(
                &directory.relative_path,
                &target
                    .file_name()
                    .map(|value| value.to_string_lossy().to_string())
                    .unwrap_or_default(),
            ),
            is_directory: false,
            size: metadata.len() as i64,
            modified: modified_of(&metadata),
            mime: mime::for_name(&target.to_string_lossy()).to_string(),
        })
    }

    pub fn collect_files_for_zip(
        &self,
        relative_paths: &[String],
    ) -> Result<Vec<(String, PathBuf)>, StorageError> {
        let mut files: Vec<(String, PathBuf)> = Vec::new();
        for path in relative_paths {
            self.collect(path, &mut files)?;
        }
        Ok(files)
    }

    fn collect(
        &self,
        relative: &str,
        files: &mut Vec<(String, PathBuf)>,
    ) -> Result<(), StorageError> {
        if files.len() > 20000 {
            return Err(StorageError::new("压缩项过多", 400));
        }

        let resolved = self.resolve_or_err(Some(relative))?;
        if resolved.full_path.is_dir() {
            for item in fs::read_dir(&resolved.full_path)
                .map_err(|_| StorageError::new("目录不存在", 404))?
                .flatten()
            {
                let name = item.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if item.file_type().map(|kind| kind.is_symlink()).unwrap_or(false) {
                    continue;
                }

                self.collect(&join_relative(&resolved.relative_path, &name), files)?;
            }
            return Ok(());
        }

        if !resolved.full_path.is_file() {
            return Err(StorageError::new("文件不存在", 404));
        }

        files.push((resolved.relative_path, resolved.full_path));
        Ok(())
    }

    pub fn stats(&self) -> StorageStats {
        StorageStats {
            used_bytes: self.used_bytes(),
            free_bytes: self.free_bytes(),
        }
    }

    fn used_bytes(&self) -> i64 {
        let mut cache = self.usage.lock().expect("usage lock");
        if let Some(measured_at) = cache.measured_at {
            if measured_at.elapsed() < Duration::from_secs(30) {
                return cache.used_bytes;
            }
        }

        cache.used_bytes = measure_directory(&self.root());
        cache.measured_at = Some(Instant::now());
        cache.used_bytes
    }

    fn free_bytes(&self) -> i64 {
        fs2::available_space(PathBuf::from(&self.settings.current().storage_root)).unwrap_or(0) as i64
    }

    fn invalidate_usage(&self) {
        self.usage.lock().expect("usage lock").measured_at = None;
    }

    fn resolve_or_err(&self, relative: Option<&str>) -> Result<PathResult, StorageError> {
        storage_path::resolve(&self.root(), relative).map_err(|error| StorageError::new(error, 400))
    }

    fn trash_directory(&self, id: &str) -> Result<PathBuf, StorageError> {
        let value = id.trim();
        let file_name = Path::new(value)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if value.is_empty()
            || value.contains("..")
            || file_name != value
        {
            return Err(StorageError::new("回收站标识非法", 400));
        }

        let directory = self.trash_root().join(value);
        if !storage_path::is_within_root(&self.trash_root(), &directory) {
            return Err(StorageError::new("回收站标识非法", 400));
        }

        Ok(directory)
    }
}

fn join_relative(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

fn parent_of(relative: &str) -> Option<String> {
    if relative.is_empty() {
        return None;
    }

    match relative.rfind('/') {
        Some(index) => Some(relative[..index].to_string()),
        None => Some(String::new()),
    }
}

fn modified_of(metadata: &fs::Metadata) -> DateTime<Utc> {
    metadata
        .modified()
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(|_| DateTime::<Utc>::from(SystemTime::UNIX_EPOCH))
}

struct ExistingInfo {
    is_directory: bool,
    is_symlink: bool,
    size: i64,
}

fn existing_info(path: &Path) -> Result<ExistingInfo, StorageError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| StorageError::new("文件或目录不存在", 404))?;
    Ok(ExistingInfo {
        is_directory: metadata.is_dir(),
        is_symlink: metadata.file_type().is_symlink(),
        size: metadata.len() as i64,
    })
}

fn entry_of_path(path: &Path, relative: &str) -> Result<FileEntry, StorageError> {
    let metadata =
        fs::metadata(path).map_err(|_| StorageError::new("文件或目录不存在", 404))?;
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();

    Ok(FileEntry {
        name: name.clone(),
        path: relative.to_string(),
        is_directory: metadata.is_dir(),
        size: if metadata.is_dir() { 0 } else { metadata.len() as i64 },
        modified: modified_of(&metadata),
        mime: if metadata.is_dir() { String::new() } else { mime::for_name(&name).to_string() },
    })
}

fn read_meta(directory: &Path) -> Option<TrashMeta> {
    let file = directory.join("meta.json");
    let text = fs::read_to_string(file).ok()?;
    serde_json::from_str(&text).ok()
}

fn sanitize_file_name(raw: &str) -> Result<String, StorageError> {
    let normalized = raw.replace('\\', "/");
    let name = normalized
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();

    if let Some(error) = storage_path::validate_segment(&name) {
        return Err(StorageError::new(error, 400));
    }

    Ok(name)
}

fn measure_directory(directory: &Path) -> i64 {
    let mut total = 0;
    let Ok(entries) = fs::read_dir(directory) else {
        return 0;
    };

    for item in entries.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }

        if file_type.is_dir() {
            total += measure_directory(&item.path());
        } else if let Ok(metadata) = item.metadata() {
            total += metadata.len() as i64;
        }
    }

    total
}
