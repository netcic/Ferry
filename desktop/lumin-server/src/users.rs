//! 用户账号服务：注册、登录校验、管理员维护（users.json 持久化）。
//!
//! 管理员凭据仍由 [`crate::auth::AuthService`] 管理；本服务只负责普通用户。

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::auth::hash_password;
use crate::settings::SettingsService;

const MAX_FAILURES: u32 = 5;
const LOCK_MINUTES: i64 = 5;
const MIN_PASSWORD_CHARS: usize = 8;
const MAX_PASSWORD_CHARS: usize = 128;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRecord {
    pub username: String,
    pub password_hash: String,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserSummary {
    pub username: String,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserLoginStatus {
    Ok,
    Invalid,
    Locked,
    Disabled,
}

pub struct UserLoginResult {
    pub status: UserLoginStatus,
    /// 登录成功时的规范用户名（原始大小写）。
    pub username: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsersFile {
    users: Vec<UserRecord>,
}

#[derive(Default)]
struct Attempt {
    failures: u32,
    locked_until: Option<DateTime<Utc>>,
}

#[derive(Default)]
struct UsersState {
    /// 键为小写用户名；记录内保留原始大小写。
    users: HashMap<String, UserRecord>,
}

pub struct UserService {
    settings: Arc<SettingsService>,
    state: Mutex<UsersState>,
    attempts: Mutex<HashMap<String, Attempt>>,
}

impl UserService {
    pub fn new(settings: Arc<SettingsService>) -> Self {
        let service = Self {
            settings,
            state: Mutex::new(UsersState::default()),
            attempts: Mutex::new(HashMap::new()),
        };
        service.load();
        service
    }

    /// users.json 路径动态跟随 storage_root；切根后落到新根（旧根不迁移）。
    fn users_file(&self) -> PathBuf {
        PathBuf::from(&self.settings.current().storage_root)
            .join(".Lumin")
            .join("users.json")
    }

    fn load(&self) {
        let Ok(text) = fs::read_to_string(self.users_file()) else {
            return;
        };
        let Ok(file) = serde_json::from_str::<UsersFile>(&text) else {
            return;
        };

        let mut state = self.state.lock().expect("users lock");
        state.users.clear();
        for record in file.users {
            state.users.insert(record.username.to_lowercase(), record);
        }
    }

    fn save(&self, state: &UsersState) -> Result<(), String> {
        let mut users: Vec<UserRecord> = state.users.values().cloned().collect();
        users.sort_by(|left, right| left.username.to_lowercase().cmp(&right.username.to_lowercase()));

        let file = UsersFile { users };
        let text = serde_json::to_string_pretty(&file)
            .map_err(|error| format!("用户数据序列化失败：{error}"))?;

        let path = self.users_file();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| format!("创建用户数据目录失败：{error}"))?;
        }
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, text).map_err(|error| format!("写入用户数据失败：{error}"))?;
        fs::rename(&temp, &path).map_err(|error| format!("保存用户数据失败：{error}"))?;
        Ok(())
    }

    pub fn list(&self) -> Vec<UserSummary> {
        let state = self.state.lock().expect("users lock");
        let mut items: Vec<UserSummary> = state
            .users
            .values()
            .map(|record| UserSummary {
                username: record.username.clone(),
                enabled: record.enabled,
                created_at: record.created_at,
                updated_at: record.updated_at,
            })
            .collect();
        items.sort_by(|left, right| left.username.to_lowercase().cmp(&right.username.to_lowercase()));
        items
    }

    pub fn get(&self, username: &str) -> Option<UserRecord> {
        let state = self.state.lock().expect("users lock");
        state.users.get(&username.to_lowercase()).cloned()
    }

    /// 创建用户（管理员新建与自助注册共用）；成功后立即创建其私有区目录。
    pub fn create(
        &self,
        username: &str,
        password: &str,
        reserved: &[String],
    ) -> Result<UserRecord, String> {
        let name = validate_username(username, reserved)?;
        validate_password(password)?;

        let mut state = self.state.lock().expect("users lock");
        let key = name.to_lowercase();
        if state.users.contains_key(&key) {
            return Err("用户名已存在".to_string());
        }

        let now = Utc::now();
        let record = UserRecord {
            username: name.clone(),
            password_hash: hash_password(password),
            enabled: true,
            created_at: now,
            updated_at: now,
        };
        state.users.insert(key, record.clone());
        self.save(&state)?;
        drop(state);

        // 立即创建私有区目录，保证用户登录即可用。
        let private_root = self.settings.current().private_root_path().join(&name);
        let _ = fs::create_dir_all(&private_root);

        Ok(record)
    }

    pub fn verify_login(&self, username: &str, password: &str) -> UserLoginResult {
        let key = username.trim().to_lowercase();
        let now = Utc::now();

        let record = {
            let state = self.state.lock().expect("users lock");
            state.users.get(&key).cloned()
        };
        let Some(record) = record else {
            // 与 Invalid 同文案，防用户名枚举；不消耗尝试次数（避免锁定未来同名注册者）。
            return UserLoginResult {
                status: UserLoginStatus::Invalid,
                username: None,
            };
        };

        if !record.enabled {
            return UserLoginResult {
                status: UserLoginStatus::Disabled,
                username: None,
            };
        }

        {
            let mut attempts = self.attempts.lock().expect("users attempts lock");
            let attempt = attempts.entry(key.clone()).or_default();
            if let Some(locked_until) = attempt.locked_until {
                if locked_until > now {
                    return UserLoginResult {
                        status: UserLoginStatus::Locked,
                        username: None,
                    };
                }
            }

            if !crate::auth::verify_password(&record.password_hash, password) {
                attempt.failures += 1;
                if attempt.failures >= MAX_FAILURES {
                    attempt.failures = 0;
                    attempt.locked_until = Some(now + Duration::minutes(LOCK_MINUTES));
                }
                return UserLoginResult {
                    status: UserLoginStatus::Invalid,
                    username: None,
                };
            }

            attempt.failures = 0;
            if attempts.len() > 10000 {
                attempts.clear();
            }
        }

        UserLoginResult {
            status: UserLoginStatus::Ok,
            username: Some(record.username),
        }
    }

    pub fn reset_password(&self, username: &str, new_password: &str) -> Result<(), String> {
        validate_password(new_password)?;

        let mut state = self.state.lock().expect("users lock");
        let key = username.trim().to_lowercase();
        let Some(record) = state.users.get_mut(&key) else {
            return Err("用户不存在".to_string());
        };

        record.password_hash = hash_password(new_password);
        record.updated_at = Utc::now();
        self.save(&state)
    }

    pub fn set_enabled(&self, username: &str, enabled: bool) -> Result<UserSummary, String> {
        let mut state = self.state.lock().expect("users lock");
        let key = username.trim().to_lowercase();
        let Some(record) = state.users.get_mut(&key) else {
            return Err("用户不存在".to_string());
        };

        record.enabled = enabled;
        record.updated_at = Utc::now();
        let summary = UserSummary {
            username: record.username.clone(),
            enabled: record.enabled,
            created_at: record.created_at,
            updated_at: record.updated_at,
        };
        self.save(&state)?;
        Ok(summary)
    }

    pub fn delete(&self, username: &str) -> Result<(), String> {
        let mut state = self.state.lock().expect("users lock");
        let key = username.trim().to_lowercase();
        if state.users.remove(&key).is_none() {
            return Err("用户不存在".to_string());
        }
        self.save(&state)?;

        self.attempts
            .lock()
            .expect("users attempts lock")
            .remove(&key);
        Ok(())
    }
}

/// 用户名校验（全系统唯一入口）：`[A-Za-z0-9_-]{2,32}`，禁止保留名。
///
/// 保留名（大小写不敏感）：`admin`、`.Lumin`，以及调用方传入的系统目录名
/// （public_folder / private_folder），防止用户名与目录树冲突或构造路径歧义。
pub fn validate_username(name: &str, reserved: &[String]) -> Result<String, String> {
    let trimmed = name.trim();
    let length = trimmed.chars().count();
    if !(2..=32).contains(&length) {
        return Err("用户名长度需为 2–32 个字符".to_string());
    }

    let valid = trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    if !valid {
        return Err("用户名仅支持字母、数字、下划线与连字符".to_string());
    }

    let lower = trimmed.to_lowercase();
    if lower == "admin" || lower == ".lumin" {
        return Err("该用户名为保留名称".to_string());
    }
    if reserved.iter().any(|value| value.trim().to_lowercase() == lower) {
        return Err("该用户名与系统目录名冲突".to_string());
    }

    Ok(trimmed.to_string())
}

fn validate_password(password: &str) -> Result<(), String> {
    let length = password.chars().count();
    if !(MIN_PASSWORD_CHARS..=MAX_PASSWORD_CHARS).contains(&length) {
        return Err(format!(
            "密码长度需为 {MIN_PASSWORD_CHARS}–{MAX_PASSWORD_CHARS} 个字符"
        ));
    }
    Ok(())
}
