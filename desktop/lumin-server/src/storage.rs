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

/// 存储区域：公共区（所有匿名/登录者可读）与用户私有区。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Public,
    Private,
}

impl Area {
    fn as_str(self) -> &'static str {
        match self {
            Area::Public => "public",
            Area::Private => "private",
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
    /// 来源区域："public" | "private"。
    pub area: String,
    /// 删除者主体："admin" 或用户名（用户仅能见到自己的条目）。
    pub owner: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    /// 共享目录（存储根）使用容量。
    pub used_bytes: i64,
    /// 磁盘可用容量。
    pub free_bytes: i64,
    /// 磁盘总容量。
    pub total_bytes: i64,
    /// 磁盘实际使用容量（总容量 - 可用容量）。
    pub disk_used_bytes: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrashMeta {
    id: String,
    original_path: String,
    is_directory: bool,
    deleted_at: DateTime<Local>,
    /// 旧数据缺省为 public / 空 owner（视为管理员删除的公共区条目）。
    #[serde(default = "default_area")]
    area: String,
    #[serde(default)]
    owner: String,
}

fn default_area() -> String {
    "public".to_string()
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

    /// 按区域解析存储根：公共区 = 共享目录；私有区 = 私有/<用户名>/。
    ///
    /// 私有区用户名经 [`crate::users::validate_username`] 严格校验（防穿越），
    /// 目录懒创建（兼容旧数据或目录被手动删除）。
    fn root_for(&self, area: Area, username: Option<&str>) -> Result<PathBuf, StorageError> {
        match area {
            Area::Public => Ok(self.settings.current().public_root_path()),
            Area::Private => {
                let name = username.unwrap_or_default().trim();
                if name.is_empty() {
                    return Err(StorageError::new("缺少目标用户", 400));
                }

                let settings = self.settings.current();
                let reserved = [
                    settings.public_folder.clone(),
                    settings.private_folder.clone(),
                ];
                let name = crate::users::validate_username(name, &reserved)
                    .map_err(|error| StorageError::new(error, 400))?;

                let root = settings.private_root_path().join(&name);
                fs::create_dir_all(&root)
                    .map_err(|error| StorageError::new(format!("私有目录不可用：{error}"), 500))?;
                Ok(root)
            }
        }
    }

    pub fn trash_root(&self) -> PathBuf {
        PathBuf::from(&self.settings.current().storage_root)
            .join(".Lumin")
            .join("trash")
    }

    pub fn temp_root(&self) -> PathBuf {
        PathBuf::from(&self.settings.current().storage_root)
            .join(".Lumin")
            .join("tmp")
    }

    pub fn list(
        &self,
        relative: Option<&str>,
        area: Area,
        username: Option<&str>,
    ) -> Result<Listing, StorageError> {
        let root = self.root_for(area, username)?;
        let resolved = Self::resolve_or_err(&root, relative)?;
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

    pub fn get_file(
        &self,
        relative: Option<&str>,
        area: Area,
        username: Option<&str>,
    ) -> Result<ResolvedFile, StorageError> {
        let root = self.root_for(area, username)?;
        let resolved = Self::resolve_or_err(&root, relative)?;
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
        area: Area,
        username: Option<&str>,
    ) -> Result<FileEntry, StorageError> {
        let root = self.root_for(area, username)?;
        let parent = Self::resolve_or_err(&root, parent_relative)?;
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

    pub fn rename(
        &self,
        relative: Option<&str>,
        new_name: &str,
        area: Area,
        username: Option<&str>,
    ) -> Result<FileEntry, StorageError> {
        let root = self.root_for(area, username)?;
        let source = Self::resolve_or_err(&root, relative)?;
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
        area: Area,
        username: Option<&str>,
    ) -> Result<FileEntry, StorageError> {
        let root = self.root_for(area, username)?;
        let source = Self::resolve_or_err(&root, relative)?;
        if source.relative_path.is_empty() {
            return Err(StorageError::new("不能移动根目录", 400));
        }

        let target = Self::resolve_or_err(&root, target_directory)?;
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

    /// 删除入回收站；`owner` 为操作主体（"admin" 或用户名），写入 meta 供权限过滤与恢复。
    pub fn trash(
        &self,
        relative: Option<&str>,
        area: Area,
        username: Option<&str>,
        owner: &str,
    ) -> Result<TrashItem, StorageError> {
        let root = self.root_for(area, username)?;
        let source = Self::resolve_or_err(&root, relative)?;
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
            area: area.as_str().to_string(),
            owner: owner.to_string(),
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
            area: meta.area,
            owner: meta.owner,
        })
    }

    /// 删除用户时把其整个私有区移入回收站（可恢复）；目录不存在时直接返回成功。
    pub fn trash_user_area(&self, username: &str) -> Result<Option<TrashItem>, StorageError> {
        let settings = self.settings.current();
        let reserved = [
            settings.public_folder.clone(),
            settings.private_folder.clone(),
        ];
        let name = crate::users::validate_username(username, &reserved)
            .map_err(|error| StorageError::new(error, 400))?;

        let source = settings.private_root_path().join(&name);
        if !source.is_dir() {
            return Ok(None);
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
            // 恢复时空相对路径即私有区根（私有/<owner>/）。
            original_path: String::new(),
            is_directory: true,
            deleted_at,
            area: Area::Private.as_str().to_string(),
            owner: name.clone(),
        };

        let result = (|| -> io::Result<()> {
            fs::write(
                item_directory.join("meta.json"),
                serde_json::to_vec(&meta)?,
            )?;
            fs::rename(&source, item_directory.join("data"))?;
            Ok(())
        })();

        if let Err(error) = result {
            let _ = fs::remove_dir_all(&item_directory);
            return Err(StorageError::new(format!("删除失败：{error}"), 500));
        }

        self.invalidate_usage();
        Ok(Some(TrashItem {
            id,
            original_path: format!("{name}/"),
            is_directory: true,
            size: 0,
            deleted_at,
            area: meta.area,
            owner: meta.owner,
        }))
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

            // 整用户区条目（空原始路径）显示为「用户名/」。
            let original_path = if meta.original_path.is_empty() && meta.area == "private" {
                format!("{}/", meta.owner)
            } else {
                meta.original_path.clone()
            };

            items.push(TrashItem {
                id: meta.id,
                original_path,
                is_directory: meta.is_directory,
                size,
                deleted_at: meta.deleted_at,
                area: meta.area,
                owner: meta.owner,
            });
        }

        items.sort_by(|left, right| right.deleted_at.cmp(&left.deleted_at));
        items
    }

    /// 读取回收站条目的 owner（旧数据无 owner 视为 "admin"），供权限过滤。
    pub fn trash_owner(&self, id: &str) -> Result<String, StorageError> {
        let directory = self.trash_directory(id)?;
        match read_meta(&directory) {
            Some(meta) if !meta.owner.is_empty() => Ok(meta.owner),
            Some(_) => Ok("admin".to_string()),
            None => Err(StorageError::new("回收站项目不存在", 404)),
        }
    }

    pub fn restore(&self, id: &str) -> Result<String, StorageError> {
        let directory = self.trash_directory(id)?;
        let Some(meta) = read_meta(&directory) else {
            return Err(StorageError::new("回收站项目不存在", 404));
        };

        // 按条目来源区域恢复到对应根：私有区条目回到其属主目录。
        let root = match meta.area.as_str() {
            "private" => {
                let owner = meta.owner.trim();
                if owner.is_empty() {
                    return Err(StorageError::new("回收站条目缺少属主", 400));
                }
                let settings = self.settings.current();
                let reserved = [
                    settings.public_folder.clone(),
                    settings.private_folder.clone(),
                ];
                let name = crate::users::validate_username(owner, &reserved)
                    .map_err(|error| StorageError::new(error, 400))?;
                let root = settings.private_root_path().join(&name);
                // 仅确保父目录存在；用户目录本身不预建（避免 make_unique 生成别名目录）。
                let _ = fs::create_dir_all(settings.private_root_path());
                root
            }
            _ => self.settings.current().public_root_path(),
        };

        let original = storage_path::resolve(&root, Some(&meta.original_path))
            .map_err(|error| StorageError::new(error, 400))?;
        // 整用户区条目（trash_user_area）的原始路径为空，恢复目标即私有区根本身。
        if original.relative_path.is_empty() && meta.area != "private" {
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

        let root_text = root.to_string_lossy().to_string();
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
        area: Area,
        username: Option<&str>,
    ) -> Result<FileEntry, StorageError> {
        if !temp_file.is_file() {
            return Err(StorageError::new("上传数据不完整", 400));
        }

        let root = self.root_for(area, username)?;
        let directory = Self::resolve_or_err(&root, directory_relative)?;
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
        area: Area,
        username: Option<&str>,
    ) -> Result<Vec<(String, PathBuf)>, StorageError> {
        let root = self.root_for(area, username)?;
        let mut files: Vec<(String, PathBuf)> = Vec::new();
        for path in relative_paths {
            Self::collect(&root, path, &mut files)?;
        }
        Ok(files)
    }

    fn collect(
        root: &Path,
        relative: &str,
        files: &mut Vec<(String, PathBuf)>,
    ) -> Result<(), StorageError> {
        if files.len() > 20000 {
            return Err(StorageError::new("压缩项过多", 400));
        }

        let resolved = Self::resolve_or_err(root, Some(relative))?;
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

                Self::collect(root, &join_relative(&resolved.relative_path, &name), files)?;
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
        let root = PathBuf::from(&self.settings.current().storage_root);
        let total = fs2::total_space(&root).unwrap_or(0) as i64;
        let free = self.free_bytes();
        StorageStats {
            used_bytes: self.used_bytes(),
            free_bytes: free,
            total_bytes: total,
            disk_used_bytes: total - free,
        }
    }

    fn used_bytes(&self) -> i64 {
        let mut cache = self.usage.lock().expect("usage lock");
        if let Some(measured_at) = cache.measured_at {
            if measured_at.elapsed() < Duration::from_secs(30) {
                return cache.used_bytes;
            }
        }

        // 统计整个存储根（跳过 `.` 开头目录），覆盖公共区与私有区。
        cache.used_bytes = measure_directory(&PathBuf::from(&self.settings.current().storage_root));
        cache.measured_at = Some(Instant::now());
        cache.used_bytes
    }

    fn free_bytes(&self) -> i64 {
        fs2::available_space(PathBuf::from(&self.settings.current().storage_root)).unwrap_or(0) as i64
    }

    fn invalidate_usage(&self) {
        self.usage.lock().expect("usage lock").measured_at = None;
    }

    fn resolve_or_err(
        root: &Path,
        relative: Option<&str>,
    ) -> Result<PathResult, StorageError> {
        storage_path::resolve(root, relative).map_err(|error| StorageError::new(error, 400))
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
