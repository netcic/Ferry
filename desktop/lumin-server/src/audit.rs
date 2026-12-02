use std::io;
use std::path::PathBuf;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub time: DateTime<Local>,
    pub action: String,
    /// 操作主体：admin / 用户名 / anonymous；旧日志为空串。
    #[serde(default)]
    pub actor: String,
    pub target: String,
    pub result: String,
    pub ip: String,
    pub user_agent: String,
    pub bytes: i64,
}

pub struct AuditService {
    directory: PathBuf,
    gate: Mutex<()>,
}

impl AuditService {
    pub fn new(storage_root: &str) -> Self {
        let directory = PathBuf::from(storage_root)
            .join(".Lumin")
            .join("audit");
        let _ = std::fs::create_dir_all(&directory);
        Self {
            directory,
            gate: Mutex::new(()),
        }
    }

    pub async fn write(
        &self,
        action: &str,
        actor: &str,
        target: &str,
        result: &str,
        ip: &str,
        user_agent: &str,
        bytes: i64,
    ) {
        let now = Local::now();
        let entry = AuditEntry {
            time: now,
            action: action.to_string(),
            actor: actor.to_string(),
            target: target.to_string(),
            result: result.to_string(),
            ip: ip.to_string(),
            user_agent: user_agent.to_string(),
            bytes,
        };

        let Ok(line) = serde_json::to_string(&entry) else {
            return;
        };

        let file = self.directory.join(format!("{}.jsonl", now.format("%Y%m")));
        let _guard = self.gate.lock().await;

        let write = async {
            use tokio::io::AsyncWriteExt as _;
            let mut handle = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file)
                .await?;
            handle.write_all(line.as_bytes()).await?;
            handle.write_all(b"\n").await?;
            Ok::<(), io::Error>(())
        };

        // 审计写入失败不应影响主流程。
        let _ = write.await;
    }

    pub async fn read_recent(&self, limit: i32) -> Vec<AuditEntry> {
        let file = self
            .directory
            .join(format!("{}.jsonl", Local::now().format("%Y%m")));
        let Ok(text) = tokio::fs::read_to_string(&file).await else {
            return Vec::new();
        };

        let take = limit.clamp(1, 1000) as usize;
        let mut entries: Vec<AuditEntry> = text
            .lines()
            .rev()
            .take(take)
            .filter_map(|line| serde_json::from_str::<AuditEntry>(line).ok())
            .collect();

        entries.reverse();
        entries
    }
}
