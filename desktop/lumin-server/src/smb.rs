//! SMB2/3 共享服务：把存储目录以只读/读写共享方式暴露给局域网。
//!
//! 默认监听 445 端口；非管理员运行时绑定会失败，错误交由界面提示。

use std::net::SocketAddr;
use std::path::PathBuf;

use smb_server::{LocalFsBackend, Share, ShutdownHandle, SmbServer};
use tokio::task::JoinHandle;

pub struct SmbHost {
    shutdown: Option<ShutdownHandle>,
    task: Option<JoinHandle<()>>,
    port: u16,
    share_name: String,
}

impl SmbHost {
    /// 启动共享；`share_name` 为空时使用 `Lumin`。
    pub async fn start(
        root: PathBuf,
        share_name: String,
        port: u16,
    ) -> Result<Self, String> {
        std::fs::create_dir_all(&root)
            .map_err(|error| format!("SMB 共享目录不可用：{error}"))?;

        let share_name = if share_name.trim().is_empty() {
            "Lumin".to_string()
        } else {
            share_name
        };

        let backend = LocalFsBackend::new(&root)
            .map_err(|error| format!("SMB 共享目录不可用：{error}"))?;

        let address: SocketAddr = format!("0.0.0.0:{port}")
            .parse()
            .map_err(|error| format!("SMB 监听地址无效：{error}"))?;

        let server = SmbServer::builder()
            .listen(address)
            .netbios_name("LUMIN")
            .share(Share::new(share_name.clone(), backend).public())
            .build()
            .map_err(|error| format!("SMB 服务初始化失败：{error}"))?;

        server.bind().await.map_err(|error| {
            format!(
                "SMB 端口 {port} 绑定失败：{error}。Windows 自带 SMB 服务（Server / LanmanServer）通常占用 445，\
                 需管理员停止该服务或改用其他端口。"
            )
        })?;

        let shutdown = server.shutdown_handle();
        let task = tokio::spawn(async move {
            let _ = server.serve().await;
        });

        Ok(Self {
            shutdown: Some(shutdown),
            task: Some(task),
            port,
            share_name,
        })
    }

    pub fn is_running(&self) -> bool {
        self.task.is_some()
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn share_name(&self) -> &str {
        &self.share_name
    }

    pub async fn stop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            shutdown.shutdown();
        }
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }

    /// 跳过等待连接关闭，用于进程退出时快速释放。
    pub fn abort(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            shutdown.shutdown();
        }
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl Drop for SmbHost {
    fn drop(&mut self) {
        self.abort();
    }
}
