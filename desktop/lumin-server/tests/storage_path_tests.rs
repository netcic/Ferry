use std::path::{Path, PathBuf};

use lumin_server::storage_path;

fn root() -> PathBuf {
    std::env::temp_dir().join("lg-root")
}

#[test]
fn resolve_rejects_malicious_paths() {
    let inputs: &[&str] = &[
        // 相对跳转
        "..",
        "../secret",
        "a/../../b",
        r"..\..\Windows",
        "a/./b",
        ".",
        // 盘符 / ADS（含冒号）
        "C:/Windows/System32",
        r"C:\Windows",
        "a/b:c",
        "file.txt:stream",
        "::$DATA",
        // 保留名
        "CON",
        "con",
        "PRN",
        "AUX",
        "NUL",
        "COM1",
        "com5.log",
        "LPT9",
        "dir/PRN.txt",
        // 结尾点 / 段内非法空白
        "file.",
        "dir./x",
        "dir /x",
        "a/\tb",
        // 隐藏项
        ".Lumin",
        ".hidden",
        "a/.secret/x",
        // 非法字符
        "a<b",
        "a>b",
        "a|b",
        "a?b",
        "a*b",
        "a\"b",
        // 控制字符
        "line\nbreak",
        "carriage\rreturn",
    ];

    for input in inputs {
        let result = storage_path::resolve(&root(), Some(input));
        assert!(result.is_err(), "应当拒绝: {input}");
    }
}

#[test]
fn resolve_rejects_too_long_segment() {
    let input = "a".repeat(256);
    assert!(storage_path::resolve(&root(), Some(&input)).is_err());
}

#[test]
fn resolve_rejects_embedded_null() {
    assert!(storage_path::resolve(&root(), Some("ab\0cd")).is_err());
}

#[test]
fn resolve_accepts_safe_paths() {
    let inputs: &[Option<&str>] = &[
        None,
        Some(""),
        Some("   "),
        Some("a"),
        Some("a/b/c"),
        Some(r"a\b\c"),
        Some("文档/报告 v2.txt"),
        Some("/etc/passwd"),
    ];

    for input in inputs {
        let result = storage_path::resolve(&root(), *input);
        assert!(
            result.is_ok(),
            "应当接受: {input:?}，错误: {:?}",
            result.err()
        );
        let result = result.unwrap();
        assert!(storage_path::is_within_root(&root(), &result.full_path));
    }
}

#[test]
fn resolve_trims_outer_whitespace() {
    let result = storage_path::resolve(&root(), Some("file ")).unwrap();
    assert_eq!("file", result.relative_path);

    let result = storage_path::resolve(&root(), Some(" leading")).unwrap();
    assert_eq!("leading", result.relative_path);

    let result = storage_path::resolve(&root(), Some("tab\t")).unwrap();
    assert_eq!("tab", result.relative_path);
}

#[test]
fn resolve_backslashes_become_forward_slash() {
    let result = storage_path::resolve(&root(), Some(r"a\b\c.txt")).unwrap();
    assert_eq!("a/b/c.txt", result.relative_path);
}

#[test]
fn resolve_root_path_resolves_to_empty_relative() {
    let result = storage_path::resolve(&root(), Some("")).unwrap();
    assert_eq!(String::new(), result.relative_path);
}

#[test]
fn is_within_root_boundaries() {
    let root = std::env::temp_dir().join("lg-a");
    assert!(storage_path::is_within_root(&root, &root));
    assert!(storage_path::is_within_root(&root, &root.join("child")));
    assert!(!storage_path::is_within_root(
        &root,
        &std::env::temp_dir().join("lg-a2")
    ));
    assert!(!storage_path::is_within_root(&root, &std::env::temp_dir()));
}

#[test]
fn make_unique_appends_counter() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.txt");
    std::fs::write(&file, "x").unwrap();

    let first = storage_path::make_unique(&file);
    assert_eq!("a (1).txt", Path::new(&first).file_name().unwrap());

    std::fs::write(&first, "x").unwrap();
    let second = storage_path::make_unique(&file);
    assert_eq!("a (2).txt", Path::new(&second).file_name().unwrap());
}

#[test]
fn make_unique_returns_same_when_free() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("free.txt");
    assert_eq!(file, storage_path::make_unique(&file));
}
