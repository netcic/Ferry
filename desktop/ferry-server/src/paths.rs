use std::path::PathBuf;

/// 与 .NET `AppPaths` 对齐的目录约定。
pub fn config_dir() -> PathBuf {
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|profile| {
                PathBuf::from(profile).join("AppData").join("Local")
            })
        })
        .unwrap_or_else(|| PathBuf::from("."));

    local_app_data.join("Ferry")
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}

pub fn auth_file() -> PathBuf {
    config_dir().join("auth.json")
}

pub fn default_storage_root() -> PathBuf {
    let profile = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));

    profile.join("Ferry").join("Storage")
}
