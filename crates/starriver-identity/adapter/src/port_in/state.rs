use std::sync::Arc;

use axum::extract::FromRef;
use regex::Regex;
use sea_orm::DatabaseConnection;
use starriver_identity_application::use_case::{
    authentication_interactor::AuthenticationInteractor,
    security_event_interactor::SecurityEventInteractor,
    user::{
        change_my_password_interactor::ChangeMyPasswordInteractor,
        paginate_interactor::PaginateInteractor, register_interactor::RegisterInteractor,
        reset_password_interactor::ResetPasswordInteractor,
    },
};
use starriver_identity_domain::user::{
    policy::BadPasswordPolicy,
    specification::{EmailSpec, PasswordSpec, UsernameSpec},
};
use starriver_shared_base::config::Auth;
use starriver_shared_infra::db::DefaultConnection;

use crate::{
    config::IdentityConfig,
    port_out::{
        persistence::{
            security_event_port::DefaultSecurityEventPort, user_query::DefaultUserQuery,
            user_repository::DefaultUserRepository,
        },
        service::{
            email_verification_service::SmtpVerificationService,
            password_hasher::Argon2PasswordHasher,
        },
    },
};

/// 应用的各个状态
#[derive(Clone)]
pub struct IdentityState {
    pub auth: Arc<Auth>,
    pub email_spec: Arc<EmailSpec>,
    pub username_spec: Arc<UsernameSpec>,
    pub password_spec: Arc<PasswordSpec>,

    /////////////////////////////////////////////////////////////////////////////////////
    pub change_my_password_interactor: Arc<
        ChangeMyPasswordInteractor<
            DefaultConnection,
            DefaultUserRepository,
            DefaultSecurityEventPort,
            Argon2PasswordHasher,
        >,
    >,
    pub paginate_interactor: Arc<PaginateInteractor<DefaultConnection, DefaultUserQuery>>,
    pub register_interactor: Arc<
        RegisterInteractor<
            DefaultConnection,
            DefaultUserQuery,
            DefaultUserRepository,
            SmtpVerificationService,
            Argon2PasswordHasher,
        >,
    >,
    pub reset_password_interactor: Arc<
        ResetPasswordInteractor<
            DefaultConnection,
            DefaultUserQuery,
            DefaultUserRepository,
            DefaultSecurityEventPort,
            SmtpVerificationService,
            Argon2PasswordHasher,
        >,
    >,

    /////////////////////////////////////////////////////////////////////////////////////
    pub authentication_interactor: Arc<
        AuthenticationInteractor<
            DefaultConnection,
            DefaultUserRepository,
            DefaultSecurityEventPort,
            Argon2PasswordHasher,
        >,
    >,
    pub security_event_interactor:
        Arc<SecurityEventInteractor<DefaultConnection, DefaultSecurityEventPort>>,
}

impl IdentityState {
    pub async fn new(
        conn: DatabaseConnection,
        auth: Arc<Auth>,
        cfg: &IdentityConfig,
    ) -> Result<Self, String> {
        let email_spec: Arc<_> = EmailSpec::new(compile("email", &cfg.regexes.email)?).into();
        let username_spec: Arc<_> =
            UsernameSpec::new(compile("username", &cfg.regexes.username)?).into();
        let password_spec: Arc<_> =
            PasswordSpec::new(compile("password", &cfg.regexes.password)?).into();

        let password_encoder: Arc<Argon2PasswordHasher> = Argon2PasswordHasher::default().into();
        let password_policy: Arc<_> = BadPasswordPolicy {
            window_minutes: cfg.bad_password.window_minutes,
            max_attempts: cfg.bad_password.max_attempts,
            lockout_minutes: cfg.bad_password.lockout_minutes,
        }
        .into();
        ////////////////////////////////////////////////////////

        let verification_code_service =
            SmtpVerificationService::new(&cfg.email_smtp).map_err(|e| e.to_string())?;

        let conn = DefaultConnection::new(conn.clone());
        ///////////////////////////////////////////////////////

        let change_my_password_interactor = ChangeMyPasswordInteractor::new(
            conn.clone(),
            DefaultUserRepository,
            DefaultSecurityEventPort,
            password_policy.clone(),
            password_encoder.clone(),
            username_spec.clone(),
            password_spec.clone(),
        )
        .into();
        let paginate_interactor = PaginateInteractor::new(conn.clone(), DefaultUserQuery).into();
        let register_interactor = RegisterInteractor::new(
            conn.clone(),
            DefaultUserQuery,
            DefaultUserRepository,
            verification_code_service.clone(),
            password_encoder.clone(),
            email_spec.clone(),
            username_spec.clone(),
            password_spec.clone(),
        )
        .into();
        let reset_password_interactor = ResetPasswordInteractor::new(
            conn.clone(),
            DefaultUserQuery,
            DefaultUserRepository,
            DefaultSecurityEventPort,
            verification_code_service.clone(),
            password_encoder.clone(),
            password_spec.clone(),
            email_spec.clone(),
        )
        .into();

        let authentication_interactor = AuthenticationInteractor::new(
            conn.clone(),
            DefaultUserRepository,
            DefaultSecurityEventPort,
            password_policy.clone(),
            password_encoder.clone(),
            email_spec.clone(),
            username_spec.clone(),
        )
        .into();

        let security_event_interactor =
            SecurityEventInteractor::new(conn.clone(), DefaultSecurityEventPort).into();

        Ok(IdentityState {
            auth,
            email_spec,
            username_spec,
            password_spec,
            change_my_password_interactor,
            paginate_interactor,
            register_interactor,
            reset_password_interactor,
            authentication_interactor,
            security_event_interactor,
        })
    }
}

impl FromRef<IdentityState> for Arc<Auth> {
    fn from_ref(state: &IdentityState) -> Arc<Auth> {
        state.auth.clone()
    }
}

/// 编译配置中的正则。`field` 让启动期错误能定位到具体配置项。
fn compile(field: &'static str, pattern: &str) -> Result<Regex, String> {
    Regex::new(pattern).map_err(|e| format!("regexes.{field} 不是合法正则：{e}"))
}

#[cfg(test)]
mod configured_spec_rules {
    use super::*;

    // 与 config-dev.toml 中的 `regexes.*` 保持一致
    const EMAIL: &str = r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$";
    const USERNAME: &str = r"^[a-zA-Z0-9_]{3,16}$";
    const PASSWORD: &str = r"^[A-Za-z0-9@$!%*?&]{8,12}$";

    fn email() -> EmailSpec {
        EmailSpec::new(compile("email", EMAIL).expect("email regex"))
    }

    fn username() -> UsernameSpec {
        UsernameSpec::new(compile("username", USERNAME).expect("username regex"))
    }

    fn password() -> PasswordSpec {
        PasswordSpec::new(compile("password", PASSWORD).expect("password regex"))
    }

    #[test]
    fn compile_error_names_the_config_field() {
        let err = compile("username", "[unclosed").unwrap_err();
        assert!(err.contains("regexes.username"), "{err}");
    }

    // ── email ──

    #[test]
    fn email_accepts_normal_address() {
        assert!(email().validate("alice@example.com").is_ok());
    }

    #[test]
    fn email_accepts_subdomain() {
        assert!(email().validate("alice@mail.example.com").is_ok());
    }

    #[test]
    fn email_rejects_missing_at() {
        assert!(email().validate("aliceexample.com").is_err());
    }

    #[test]
    fn email_rejects_missing_tld() {
        assert!(email().validate("alice@example").is_err());
    }

    #[test]
    fn email_rejects_empty() {
        assert!(email().validate("").is_err());
    }

    #[test]
    fn email_rejects_unicode() {
        assert!(email().validate("用户@example.com").is_err());
    }

    // ── username ──

    #[test]
    fn username_accepts_letters() {
        assert!(username().validate("alice").is_ok());
    }

    #[test]
    fn username_accepts_min_length() {
        assert!(username().validate("abc").is_ok());
    }

    #[test]
    fn username_accepts_max_length() {
        assert!(username().validate("1234567890123456").is_ok());
    }

    #[test]
    fn username_rejects_too_short() {
        assert!(username().validate("ab").is_err());
    }

    #[test]
    fn username_rejects_too_long() {
        assert!(username().validate("12345678901234567").is_err());
    }

    #[test]
    fn username_rejects_empty() {
        assert!(username().validate("").is_err());
    }

    #[test]
    fn username_rejects_unicode() {
        assert!(username().validate("用户").is_err());
    }

    // ── password ──

    #[test]
    fn password_accepts_meeting_requirements() {
        assert!(password().validate("Abcd1234!").is_ok());
    }

    #[test]
    fn password_accepts_min_length() {
        assert!(password().validate("Abc123!x").is_ok());
    }

    #[test]
    fn password_accepts_max_length() {
        assert!(password().validate("Abc123!xAbc1").is_ok());
    }

    #[test]
    fn password_rejects_empty() {
        assert!(password().validate("").is_err());
    }

    #[test]
    fn password_rejects_too_short() {
        assert!(password().validate("Ab1!").is_err());
    }

    #[test]
    fn password_rejects_too_long() {
        assert!(password().validate(&"A".repeat(13)).is_err());
    }

    #[test]
    fn password_rejects_unicode() {
        assert!(password().validate("Abcd密码123!").is_err());
    }
}
