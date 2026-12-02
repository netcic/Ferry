use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::paths;
use crate::storage_path;

/// 与 `src/Lumin.Core/Settings.cs` 对齐的设置项（JSON 使用 camelCase）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub site_name: String,
    pub storage_root: String,
    pub port: u16,
    pub bind_address: String,
    /// 作为主局域网地址使用的网卡 IP；为空时自动选择。
    pub lan_address: String,
    pub public_folder: String,
    pub default_upload_folder: String,
    pub anonymous_upload: bool,
    pub anonymous_upload_rate_per_minute: i32,
    pub max_upload_bytes: i64,
    pub storage_quota_bytes: i64,
    pub trash_retention_days: i32,
    pub session_timeout_minutes: i32,
    /// 允许局域网用户自助注册账号（门户热生效）。
    #[serde(default)]
    pub allow_registration: bool,
    /// 私有文件区根目录名（每用户一个子目录）。
    #[serde(default = "default_private_folder")]
    pub private_folder: String,
    pub start_with_windows: bool,
    pub minimize_to_tray: bool,
    pub webdav_enabled: bool,
    pub smb_enabled: bool,
    pub smb_port: u16,
    pub smb_share_name: String,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            site_name: "Lumin".to_string(),
            storage_root: paths::default_storage_root().to_string_lossy().to_string(),
            port: 8109,
            bind_address: "0.0.0.0".to_string(),
            lan_address: String::new(),
            public_folder: "共享".to_string(),
            default_upload_folder: "上传".to_string(),
            anonymous_upload: true,
            anonymous_upload_rate_per_minute: 60,
            max_upload_bytes: 10_i64 * 1024 * 1024 * 1024,
            storage_quota_bytes: 0,
            trash_retention_days: 30,
            session_timeout_minutes: 480,
            allow_registration: false,
            private_folder: default_private_folder(),
            start_with_windows: false,
            minimize_to_tray: true,
            webdav_enabled: true,
            smb_enabled: true,
            smb_port: 445,
            smb_share_name: "Lumin".to_string(),
            theme: "system".to_string(),
        }
    }
}

impl Settings {
    pub fn public_root_path(&self) -> PathBuf {
        PathBuf::from(&self.storage_root).join(&self.public_folder)
    }

    /// 私有文件区根目录：每用户一个子目录。
    pub fn private_root_path(&self) -> PathBuf {
        PathBuf::from(&self.storage_root).join(&self.private_folder)
    }

    /// SMB / WebDAV 共享根目录：整个存储目录。
    pub fn share_root_path(&self) -> PathBuf {
        PathBuf::from(&self.storage_root)
    }
}

fn default_private_folder() -> String {
    "私有".to_string()
}

/// SMB 共享名只保留字母、数字、`-`、`_`、`.`，其余替换为 `_`。
fn sanitize_share_name(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return "Lumin".to_string();
    }

    let cleaned: String = trimmed
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                ch
            } else {
                '_'
            }
        })
        .collect();

    if cleaned.trim_matches(['.', '_']).is_empty() {
        "Lumin".to_string()
    } else {
        cleaned
    }
}

pub struct SettingsService {
    config_file: PathBuf,
    settings: RwLock<Settings>,
}

impl SettingsService {
    pub fn new(config_file: Option<PathBuf>) -> Self {
        Self {
            config_file: config_file.unwrap_or_else(paths::config_file),
            settings: RwLock::new(Settings::default()),
        }
    }

    pub fn config_file(&self) -> &Path {
        &self.config_file
    }

    pub fn current(&self) -> Settings {
        self.settings.read().expect("settings lock").clone()
    }

    /// 加载配置；文件缺失时写入默认值，损坏时保留默认值（下次保存覆盖）。
    pub fn load(&self) {
        if let Some(parent) = self.config_file.parent() {
            let _ = fs::create_dir_all(parent);
        }

        if self.config_file.exists() {
            match fs::read_to_string(&self.config_file) {
                Ok(text) => {
                    if let Ok(loaded) = serde_json::from_str::<Settings>(&text) {
                        let sanitized = sanitize(loaded);
                        *self.settings.write().expect("settings lock") = sanitized;
                        return;
                    }
                }
                Err(_) => {
                    // 文件被占用或不可读：保留默认值。
                }
            }
        }

        let current = self.current();
        let _ = self.save(&current);
        self.ensure_directories(&self.current());
    }

    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        let sanitized = sanitize(settings.clone());
        *self.settings.write().expect("settings lock") = sanitized.clone();

        self.ensure_directories(&sanitized);

        if let Some(parent) = self.config_file.parent() {
            fs::create_dir_all(parent)?;
        }

        let pretty = serde_json::to_string_pretty(&sanitized)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let temp = self.config_file.with_extension("json.tmp");
        fs::write(&temp, pretty)?;
        fs::rename(&temp, &self.config_file)?;
        Ok(())
    }

    pub fn ensure_directories(&self, settings: &Settings) {
        let root = PathBuf::from(&settings.storage_root);
        let public = root.join(&settings.public_folder);
        let private = root.join(&settings.private_folder);
        let legacy = root.join(".Lumin");

        let _ = fs::create_dir_all(&root);
        let _ = fs::create_dir_all(&public);
        let _ = fs::create_dir_all(&private);
        let _ = fs::create_dir_all(legacy.join("tmp"));
        let _ = fs::create_dir_all(legacy.join("trash"));
        let _ = fs::create_dir_all(legacy.join("audit"));
        let _ = fs::create_dir_all(public.join(&settings.default_upload_folder));
    }
}

/// 与 `SettingsService.Sanitize` 对齐的边界修正。
pub fn sanitize(mut settings: Settings) -> Settings {
    if settings.storage_root.trim().is_empty() {
        settings.storage_root = paths::default_storage_root().to_string_lossy().to_string();
    }

    settings.storage_root = storage_path::absolute_path(Path::new(&settings.storage_root))
        .to_string_lossy()
        .to_string();

    if settings.port == 0 {
        settings.port = 8109;
    }

    if settings.bind_address.trim().is_empty() {
        settings.bind_address = "0.0.0.0".to_string();
    }

    settings.lan_address = settings.lan_address.trim().to_string();

    if settings.public_folder.trim().is_empty() {
        settings.public_folder = "共享".to_string();
    }

    // 私有目录名必须合法且不与公共目录冲突，否则回退默认值。
    {
        let fallback = default_private_folder();
        let name = settings.private_folder.trim().to_string();
        let invalid = name.is_empty()
            || storage_path::validate_segment(&name).is_some()
            || name.eq_ignore_ascii_case(&settings.public_folder);
        settings.private_folder = if invalid { fallback } else { name };
    }

    if settings.default_upload_folder.trim().is_empty() {
        settings.default_upload_folder = "上传".to_string();
    }

    if settings.anonymous_upload_rate_per_minute <= 0 {
        settings.anonymous_upload_rate_per_minute = 60;
    }

    if !(5..=43200).contains(&settings.session_timeout_minutes) {
        settings.session_timeout_minutes = 480;
    }

    if settings.smb_port == 0 {
        settings.smb_port = 445;
    }

    settings.smb_share_name = sanitize_share_name(&settings.smb_share_name);

    settings
}
