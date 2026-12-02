use lumin_server::auth::{AuthService, LoginStatus};

struct Fixture {
    _dir: tempfile::TempDir,
    service: AuthService,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let service = AuthService::new(Some(dir.path().join("auth.json")), 30);
        Self { _dir: dir, service }
    }

    fn new_persistent(&self) -> AuthService {
        AuthService::new(Some(self._dir.path().join("auth.json")), 30)
    }
}

#[test]
fn login_before_setup_is_not_configured() {
    let fixture = Fixture::new();
    let result = fixture.service.login("password", "ip");
    assert_eq!(LoginStatus::NotConfigured, result.status);
    assert!(result.session.is_none());
}

#[test]
fn setup_only_once() {
    let fixture = Fixture::new();
    assert!(fixture.service.setup("password123"));
    assert!(!fixture.service.setup("password123"));
    assert!(fixture.service.is_configured());
}

#[test]
fn login_success_returns_valid_session() {
    let fixture = Fixture::new();
    fixture.service.setup("password123");

    let result = fixture.service.login("password123", "ip");
    assert_eq!(LoginStatus::Ok, result.status);
    let session = result.session.unwrap();
    assert_ne!(session.token, session.csrf);

    let validated = fixture.service.validate(Some(&session.token)).unwrap();
    assert_eq!(session.csrf, validated.csrf);
}

#[test]
fn wrong_password_is_invalid() {
    let fixture = Fixture::new();
    fixture.service.setup("password123");
    assert_eq!(
        LoginStatus::Invalid,
        fixture.service.login("wrong", "ip").status
    );
}

#[test]
fn locks_after_five_failures() {
    let fixture = Fixture::new();
    fixture.service.setup("password123");

    for _ in 0..5 {
        assert_eq!(
            LoginStatus::Invalid,
            fixture.service.login("wrong", "ip").status
        );
    }

    assert_eq!(
        LoginStatus::Locked,
        fixture.service.login("password123", "ip").status
    );

    // 其他来源不受影响。
    assert_eq!(
        LoginStatus::Ok,
        fixture.service.login("password123", "ip2").status
    );
}

#[test]
fn logout_invalidates_session() {
    let fixture = Fixture::new();
    fixture.service.setup("password123");
    let session = fixture.service.login("password123", "ip").session.unwrap();

    fixture.service.logout(Some(&session.token));
    assert!(fixture.service.validate(Some(&session.token)).is_none());
}

#[test]
fn validate_unknown_or_missing_token() {
    let fixture = Fixture::new();
    assert!(fixture.service.validate(None).is_none());
    assert!(fixture.service.validate(Some("nope")).is_none());
}

#[test]
fn setup_state_persists_across_instances() {
    let fixture = Fixture::new();
    fixture.service.setup("password123");

    let reloaded = fixture.new_persistent();
    assert!(reloaded.is_configured());
    assert_eq!(
        LoginStatus::Ok,
        reloaded.login("password123", "ip").status
    );
}
