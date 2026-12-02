use std::path::{Component, Path, PathBuf};

/// 与 .NET `PathResult` 对齐：成功时给出绝对路径与规范化相对路径。
#[derive(Clone, Debug)]
pub struct PathResult {
    pub full_path: PathBuf,
    pub relative_path: String,
}

const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// 反斜杠统一为斜杠，去掉首尾空白与空段，保持相对路径语义。
pub fn normalize(relative: Option<&str>) -> String {
    let Some(relative) = relative else {
        return String::new();
    };

    let value = relative.replace('\\', "/");
    let value = value.trim();
    value
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

pub fn resolve(root: &Path, relative: Option<&str>) -> Result<PathResult, String> {
    let normalized = normalize(relative);
    let root_full = absolute_path(root);

    if normalized.is_empty() {
        return Ok(PathResult {
            full_path: root_full,
            relative_path: String::new(),
        });
    }

    for segment in normalized.split('/') {
        if let Some(error) = validate_segment(segment) {
            return Err(error.to_string());
        }
    }

    let combined = absolute_path(&root_full.join(normalized.replace('/', std::path::MAIN_SEPARATOR_STR)));
    if !is_within_root(&root_full, &combined) {
        return Err("路径超出存储根范围".to_string());
    }

    Ok(PathResult {
        full_path: combined,
        relative_path: normalized,
    })
}

pub fn validate_segment(segment: &str) -> Option<&'static str> {
    if segment.is_empty() {
        return Some("路径段为空");
    }

    if segment == "." || segment == ".." {
        return Some("路径中包含相对跳转");
    }

    if segment.starts_with('.') {
        return Some("隐藏目录不可访问");
    }

    if segment.chars().count() > 255 {
        return Some("文件名过长");
    }

    if segment.ends_with('.') || segment.ends_with(' ') {
        return Some("文件名不能以点或空格结尾");
    }

    if segment.starts_with(' ') || segment.ends_with('\t') {
        return Some("文件名包含非法空白");
    }

    if segment.contains(':') {
        return Some("文件名包含非法字符");
    }

    if segment.chars().any(|ch| ch.is_control()) {
        return Some("文件名包含控制字符");
    }

    // Windows 文件名非法字符：< > : " / \ | ? *
    if segment.chars().any(|ch| matches!(ch, '<' | '>' | '"' | '|' | '?' | '*')) {
        return Some("文件名包含非法字符");
    }

    let stem = Path::new(segment)
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();
    if RESERVED_NAMES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(&stem))
    {
        return Some("文件名为系统保留名称");
    }

    None
}

/// 词法级绝对路径（不触碰文件系统，目标可能尚不存在）。
pub fn absolute_path(path: &Path) -> PathBuf {
    let base = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };

    let mut parts: Vec<Component> = Vec::new();
    for component in base.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(parts.last(), Some(Component::Normal(_))) {
                    parts.pop();
                } else if !matches!(parts.last(), Some(Component::RootDir) | Some(Component::Prefix(_)))
                {
                    parts.push(component);
                }
            }
            other => parts.push(other),
        }
    }

    let mut result = PathBuf::new();
    for part in parts {
        result.push(part.as_os_str());
    }

    trim_end_separator(&result)
}

/// Windows 路径比较（不区分大小写，统一反斜杠）。
pub fn is_within_root(root: &Path, candidate: &Path) -> bool {
    let root = comparable(root);
    let candidate = comparable(candidate);

    candidate == root || candidate.starts_with(&format!("{root}\\"))
}

fn trim_end_separator(path: &Path) -> PathBuf {
    let text = path.as_os_str().to_string_lossy().to_string();
    let trimmed = text.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        PathBuf::from(text)
    } else {
        PathBuf::from(trimmed)
    }
}

fn comparable(path: &Path) -> String {
    path.as_os_str()
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// 重名时生成 `name (1).ext` 形式的新路径。
pub fn make_unique(full_path: &Path) -> PathBuf {
    if !full_path.exists() {
        return full_path.to_path_buf();
    }

    let directory = full_path.parent().unwrap_or_else(|| Path::new(""));
    let stem = full_path
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();
    let extension = full_path
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy()))
        .unwrap_or_default();

    for index in 1..10000 {
        let candidate = directory.join(format!("{stem} ({index}){extension}"));
        if !candidate.exists() {
            return candidate;
        }
    }

    full_path.to_path_buf()
}
