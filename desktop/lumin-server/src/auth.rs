use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use chrono::{DateTime, Duration, Utc};
use constant_time_eq::constant_time_eq;
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::paths;

pub const COOKIE_NAME: &str = "lg_session";
const SCHEME: &str = "pbkdf2-sha256";
const DEFAULT_ITERATIONS: u32 = 210_000;
const MAX_FAILURES: u32 = 5;
const LOCK_MINUTES: i64 = 5;

#[derive(Clone, Debug)]
pub struct Session {
    pub token: String,
    pub csrf: String,
    pub expires_at: DateTime<Utc>,
    /// 会话主体：`"admin"` 或用户名。
    pub principal: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginStatus {
    Ok,
    NotConfigured,
    Invalid,
    Locked,
}

#[derive(Clone, Debug)]
pub struct LoginResult {
    pub status: LoginStatus,
    pub session: Option<Session>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthState {
    hash: String,
    created_at: DateTime<Utc>,
}

#[derive(Default)]
struct Attempt {
    failures: u32,
    locked_until: Option<DateTime<Utc>>,
}

pub struct AuthService {
    auth_file: PathBuf,
    session_minutes: i32,
    state: Mutex<Option<AuthState>>,
    sessions: Mutex<HashMap<String, Session>>,
    attempts: Mutex<HashMap<String, Attempt>>,
}

impl AuthService {
    pub fn new(auth_file: Option<PathBuf>, session_minutes: i32) -> Self {
        let service = Self {
            auth_file: auth_file.unwrap_or_else(paths::auth_file),
            session_minutes,
            state: Mutex::new(None),
            sessions: Mutex::new(HashMap::new()),
            attempts: Mutex::new(HashMap::new()),
        };
        service.load();
        service
    }

    pub fn is_configured(&self) -> bool {
        self.state.lock().expect("auth lock").is_some()
    }

    /// 首次初始化；已初始化时返回 false。
    pub fn setup(&self, password: &str) -> bool {
        let mut state = self.state.lock().expect("auth lock");
        if state.is_some() {
            return false;
        }

        let created = AuthState {
            hash: hash_password(password),
            created_at: Utc::now(),
        };

        if let Some(parent) = self.auth_file.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let temp = self.auth_file.with_extension("json.tmp");
        let Ok(text) = serde_json::to_string_pretty(&created) else {
            return false;
        };
        if fs::write(&temp, text).is_err() || fs::rename(&temp, &self.auth_file).is_err() {
            return false;
        }

        *state = Some(created);
        true
    }

    pub fn login(&self, password: &str, client_key: &str) -> LoginResult {
        let now = Utc::now();

        {
            let mut attempts = self.attempts.lock().expect("auth lock");
            let attempt = attempts.entry(client_key.to_string()).or_default();

            if let Some(locked_until) = attempt.locked_until {
                if locked_until > now {
                    return LoginResult {
                        status: LoginStatus::Locked,
                        session: None,
                    };
                }
            }

            let state = self.state.lock().expect("auth lock");
            let Some(state) = state.as_ref() else {
                return LoginResult {
                    status: LoginStatus::NotConfigured,
                    session: None,
                };
            };

            if !verify_password(&state.hash, password) {
                attempt.failures += 1;
                if attempt.failures >= MAX_FAILURES {
                    attempt.failures = 0;
                    attempt.locked_until = Some(now + Duration::minutes(LOCK_MINUTES));
                }

                return LoginResult {
                    status: LoginStatus::Invalid,
                    session: None,
                };
            }

            attempt.failures = 0;
        }

        let session = self.create_session("admin");
        self.cleanup_expired(now);
        LoginResult {
            status: LoginStatus::Ok,
            session: Some(session),
        }
    }

    /// 以指定主体（管理员或用户名）发放新会话。
    pub fn create_session(&self, principal: &str) -> Session {
        let now = Utc::now();
        let session = Session {
            token: new_token(32),
            csrf: new_token(32),
            expires_at: now + Duration::minutes(self.session_minutes as i64),
            principal: principal.to_string(),
        };

        let mut sessions = self.sessions.lock().expect("auth lock");
        sessions.insert(session.token.clone(), session.clone());
        drop(sessions);

        self.cleanup_expired(now);
        session
    }

    /// 移除某主体的全部会话（停用 / 重置密码 / 删除用户时调用）。
    pub fn revoke_principal(&self, principal: &str) {
        let principal = principal.to_lowercase();
        let mut sessions = self.sessions.lock().expect("auth lock");
        sessions.retain(|_, session| session.principal.to_lowercase() != principal);
    }

    pub fn validate(&self, token: Option<&str>) -> Option<Session> {
        let token = token?;
        if token.is_empty() {
            return None;
        }

        let mut sessions = self.sessions.lock().expect("auth lock");
        let session = sessions.get(token).cloned()?;
        if session.expires_at <= Utc::now() {
            sessions.remove(token);
            return None;
        }

        Some(session)
    }

    pub fn logout(&self, token: Option<&str>) {
        if let Some(token) = token {
            if !token.is_empty() {
                self.sessions.lock().expect("auth lock").remove(token);
            }
        }
    }

    fn load(&self) {
        let Ok(text) = fs::read_to_string(&self.auth_file) else {
            return;
        };

        if let Ok(state) = serde_json::from_str::<AuthState>(&text) {
            *self.state.lock().expect("auth lock") = Some(state);
        }
    }

    fn cleanup_expired(&self, now: DateTime<Utc>) {
        let mut sessions = self.sessions.lock().expect("auth lock");
        sessions.retain(|_, session| session.expires_at > now);
        drop(sessions);

        let mut attempts = self.attempts.lock().expect("auth lock");
        if attempts.len() > 10000 {
            attempts.clear();
        }
    }
}

/// pbkdf2-sha256$iterations$salt$hash（Base64 标准编码，与 .NET 实现一致）。
pub fn hash_password(password: &str) -> String {
    hash_password_with(password, DEFAULT_ITERATIONS)
}

pub fn hash_password_with(password: &str, iterations: u32) -> String {
    let mut salt = [0u8; 16];
    rand::rng().fill_bytes(&mut salt);

    let mut hash = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut hash);

    use base64::Engine as _;
    let engine = base64::engine::general_purpose::STANDARD;
    format!(
        "{}${}${}${}",
        SCHEME,
        iterations,
        engine.encode(salt),
        engine.encode(hash)
    )
}

pub fn verify_password(stored: &str, password: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 4 || parts[0] != SCHEME {
        return false;
    }

    let Ok(iterations) = parts[1].parse::<u32>() else {
        return false;
    };
    if iterations < 1000 {
        return false;
    }

    use base64::Engine as _;
    let engine = base64::engine::general_purpose::STANDARD;
    let Ok(salt) = engine.decode(parts[2]) else {
        return false;
    };
    let Ok(expected) = engine.decode(parts[3]) else {
        return false;
    };
    if expected.is_empty() {
        return false;
    }

    let mut actual = vec![0u8; expected.len()];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut actual);
    constant_time_eq(&actual, &expected)
}

/// 32 字节随机 token，Base64url 无填充（与 .NET `Crypto.NewToken` 一致）。
pub fn new_token(byte_count: usize) -> String {
    let mut bytes = vec![0u8; byte_count];
    rand::rng().fill_bytes(&mut bytes);

    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .encode(bytes)
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

/// 用于回收站标识的随机十六进制串（等价于 Guid.ToString("N") 片段）。
pub fn random_hex(length: usize) -> String {
    let mut bytes = vec![0u8; length.div_ceil(2)];
    rand::rng().fill_bytes(&mut bytes);
    let text = bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    text[..length].to_string()
}
