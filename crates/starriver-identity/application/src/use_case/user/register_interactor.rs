use std::sync::Arc;

use starriver_identity_domain::user::{
    entity::User,
    port::PasswordHasher,
    specification::{EmailSpec, PasswordSpec, UsernameSpec},
    value_object::{Email, RawPassword, Username},
};
use starriver_shared_base::db::Connection;
use tracing::{error, info, warn};

use crate::{
    dto::user_dto::input::UserRegisterCmd,
    error::CtxError,
    port::{
        email_verification_service::EmailVerificationService, user_query::UserQuery,
        user_repository::UserRepository,
    },
};

pub struct RegisterInteractor<Conn, UQ, UR, VCS, PH> {
    conn: Conn,
    user_query: UQ,
    user_repo: UR,
    verification_code_service: VCS,
    password_hasher: Arc<PH>,
    email_spec: Arc<EmailSpec>,
    username_spec: Arc<UsernameSpec>,
    password_spec: Arc<PasswordSpec>,
}

impl<Conn, UQ, UR, VCS, PH> RegisterInteractor<Conn, UQ, UR, VCS, PH>
where
    Conn: Connection,
    UQ: UserQuery<Conn>,
    UR: UserRepository<Conn>,
    VCS: EmailVerificationService,
    PH: PasswordHasher,
{
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        conn: Conn,
        user_query: UQ,
        user_repo: UR,
        verification_code_service: VCS,
        password_hasher: Arc<PH>,
        email_spec: Arc<EmailSpec>,
        username_spec: Arc<UsernameSpec>,
        password_spec: Arc<PasswordSpec>,
    ) -> Self {
        Self {
            conn,
            user_query,
            user_repo,
            verification_code_service,
            password_hasher,
            email_spec,
            username_spec,
            password_spec,
        }
    }

    /// 发送邮箱验证邮件，永远不返回失败以防暴力核验邮箱
    pub async fn send_register_email(&self, email: &str) -> Result<(), CtxError> {
        let email = &Email::new(email, &self.email_spec)?;
        match self.user_query.exists_by_email(&self.conn, email).await {
            Ok(true) => {
                warn!(to=%email.as_str(), "email already registered, skipping verification");
                Ok(())
            }
            Ok(false) => {
                if let Err(e) = self.verification_code_service.send_code(email).await {
                    error!(to=%email.as_str(), error=%e, "send verification email failed");
                }
                Ok(())
            }
            Err(e) => {
                error!(to=%email.as_str(), error=%e, "find user by email failed");
                Ok(())
            }
        }
    }

    pub async fn register_user(&self, cmd: UserRegisterCmd) -> Result<(), CtxError> {
        let username = Username::new(&cmd.username, &self.username_spec)?;
        let password = RawPassword::new(&cmd.password, &self.password_spec)?;
        let email = Email::new(&cmd.email, &self.email_spec)?;

        let verification_code = cmd.verification_code.as_str();
        let matches = self
            .verification_code_service
            .check_code(&email, verification_code)
            .await
            .inspect_err(
                |e| info!(email=%email.as_str(), error=%e, "register user check code failed"),
            )?;
        if !matches {
            return Err(CtxError::InvalidInput(
                "Invalid verification code".to_string(),
            ));
        }

        let user = User::register(
            username,
            &password,
            email.clone(),
            self.password_hasher.as_ref(),
        )?;
        self.user_repo
            .insert(&self.conn, user)
            .await
            .inspect_err(|e| error!(error=%e, "repository insert user failed"))?;

        // 业务成功后再消费验证码；消费失败只记日志，用户已经创建成功
        if let Err(e) = self
            .verification_code_service
            .consume_code(&email, verification_code)
            .await
        {
            error!(email=%&email.as_str(), error=%e, "consume verification code failed");
        }
        Ok(())
    }
}
