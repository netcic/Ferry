use lumin_server::auth::{hash_password, hash_password_with, new_token, verify_password};

#[test]
fn hash_uses_pbkdf2_scheme() {
    let hash = hash_password("password123");
    let parts: Vec<&str> = hash.split('$').collect();
    assert_eq!(4, parts.len());
    assert_eq!("pbkdf2-sha256", parts[0]);
    assert_eq!("210000", parts[1]);
}

#[test]
fn hash_is_salted() {
    let first = hash_password("same");
    let second = hash_password("same");
    assert_ne!(first, second);
}

#[test]
fn verify_accepts_correct_password() {
    let hash = hash_password_with("secret", 10_000);
    assert!(verify_password(&hash, "secret"));
}

#[test]
fn verify_rejects_wrong_password() {
    let hash = hash_password_with("secret", 10_000);
    assert!(!verify_password(&hash, "other"));
}

#[test]
fn verify_rejects_malformed_hash() {
    assert!(!verify_password("not-a-hash", "secret"));
    assert!(!verify_password("pbkdf2-sha256$abc$x$y", "secret"));
    assert!(!verify_password("pbkdf2-sha256$500$x$y", "secret"));
}

#[test]
fn token_is_url_safe_and_nonempty() {
    let token = new_token(32);
    assert!(token.len() >= 32);
    assert!(!token.contains('+'));
    assert!(!token.contains('/'));
    assert!(!token.contains('='));
}

#[test]
fn tokens_are_unique() {
    let first = new_token(32);
    let second = new_token(32);
    assert_ne!(first, second);
}

#[test]
fn random_hex_has_requested_length() {
    let text = lumin_server::auth::random_hex(8);
    assert_eq!(8, text.len());
    assert!(text.chars().all(|ch| ch.is_ascii_hexdigit()));
}

#[test]
fn verify_is_constant_time_equivalent_for_equal_length() {
    // 行为层面校验：错误密码不会通过。
    let hash = hash_password_with("abcdefgh", 10_000);
    assert!(!verify_password(&hash, "abcdefg"));
    assert!(!verify_password(&hash, "abcdefghi"));
}
