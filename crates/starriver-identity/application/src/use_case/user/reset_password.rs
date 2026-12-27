use std::sync::Arc;

use starriver_identity_domain::user::{
    port::PasswordHasher,
    specification::{EmailSpec, PasswordSpec},
    value_object::{Email, RawPassword},
};
use starriver_shared_base::db::Connection;
use time::OffsetDateTime;
use tracing::warn;

use crate::{
    dto::user_dto::input::ResetPasswordCmd,
    error::CtxError,
    port::{
        email_verification_service::EmailVerificationService,
        security_event_port::SecurityEventPort, user_query::UserQuery,
        user_repository::UserRepository,
    },
    use_case::user::common_flow::VerificationCodeFlow,
};

use super::common_persistence::save_user;

pub struct ResetPasswordInteractor<Conn, UQ, UR, SEP, VCS, PH> {
    conn: Conn,
    user_query: UQ,
    user_repo: UR,
    security_event_port: SEP,
    verification_code_flow: VerificationCodeFlow<VCS>,
    password_hasher: Arc<PH>,
    password_spec: Arc<PasswordSpec>,
    email_spec: Arc<EmailSpec>,
}

impl<Conn, UQ, UR, SEP, VCS, PH> ResetPasswordInteractor<Conn, UQ, UR, SEP, VCS, PH>
where
    Conn: Connection,
    UQ: UserQuery<Conn>,
    UR: UserRepository<Conn> + UserRepository<Conn::Transaction>,
    SEP: SecurityEventPort<Conn::Transaction>,
    VCS: EmailVerificationService,
    PH: PasswordHasher,
{
    /// 新建
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        conn: Conn,
        user_query: UQ,
        user_repo: UR,
        security_event_port: SEP,
        verification_code_srv: VCS,
        password_hasher: Arc<PH>,
        password_spec: Arc<PasswordSpec>,
        email_spec: Arc<EmailSpec>,
    ) -> Self {
        let verification_code_flow = VerificationCodeFlow::new(verification_code_srv);
        Self {
            conn,
            user_query,
            user_repo,
            security_event_port,
            verification_code_flow,
            password_hasher,
            password_spec,
            email_spec,
        }
    }

    /// Generates a 6-digit verification code, stores it in the cache with TTL,
    /// and sends it to the email of the account.
    ///
    /// If no account matches, it silently returns `Ok(())` to prevent enumeration.
    ///
    /// # Arguments
    /// * `email` - registered user's email.
    pub async fn send_verification_code(&self, email: &str) -> Result<(), CtxError> {
        let email = &Email::new(email, &self.email_spec)?;
        self.verification_code_flow
            .send_code(email, async || {
                self.user_query
                    .exists_by_email(&self.conn, email)
                    .await
                    .map_err(CtxError::from)
            })
            .await;
        Ok(())
    }

    /// Resets the user's password using a verification code.
    ///
    /// # Arguments
    /// * `cmd` - Contains the target email, verification code, and the new password.
    ///
    /// # Errors
    /// Returns `CtxError` if the code is invalid/expired, or the password update fails.
    pub async fn reset_password_with_verification_code(
        &self,
        cmd: ResetPasswordCmd,
    ) -> Result<(), CtxError> {
        if cmd.new_password.ne(&cmd.new_password_confirm) {
            return Err(CtxError::InvalidInput(
                "New password and confirmation do not match".to_owned(),
            ));
        }
        let raw_password = RawPassword::new(&cmd.new_password, &self.password_spec)?;
        let email = Email::new(&cmd.email, &self.email_spec)?;
        let code = cmd.verification_code;

        let business = async || {
            let Some(mut user) = self.user_repo.find_by_email(&self.conn, &email).await? else {
                warn!(email = %email.as_str(), "account not found after code validation");
                return Err(CtxError::InvalidInput(format!(
                    "bad verification code for {}",
                    email.as_str()
                )));
            };

            let original = user.clone();
            user.reset_password(
                &raw_password,
                self.password_hasher.as_ref(),
                OffsetDateTime::now_utc(),
            )?;
            save_user(
                &self.conn,
                &self.user_repo,
                &self.security_event_port,
                original,
                user,
            )
            .await?;
            Ok(())
        };

        self.verification_code_flow
            .with_verification_code(&email, &code, business)
            .await
    }
}
