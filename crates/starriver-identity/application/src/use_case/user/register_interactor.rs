use std::sync::Arc;

use starriver_identity_domain::user::{
    entity::User,
    port::PasswordHasher,
    specification::{EmailSpec, PasswordSpec, UsernameSpec},
    value_object::{Email, RawPassword, Username},
};
use starriver_shared_base::db::Connection;
use tracing::error;

use crate::{
    dto::user_dto::input::UserRegisterCmd,
    error::CtxError,
    port::{
        email_verification_service::EmailVerificationService, user_query::UserQuery,
        user_repository::UserRepository,
    },
    use_case::user::common_flow::VerificationCodeFlow,
};

pub struct RegisterInteractor<Conn, UQ, UR, VCS, PH> {
    conn: Conn,
    user_query: UQ,
    user_repo: UR,
    verification_code_flow: VerificationCodeFlow<VCS>,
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
        verification_code_srv: VCS,
        password_hasher: Arc<PH>,
        email_spec: Arc<EmailSpec>,
        username_spec: Arc<UsernameSpec>,
        password_spec: Arc<PasswordSpec>,
    ) -> Self {
        let verification_code_flow = VerificationCodeFlow::new(verification_code_srv);
        Self {
            conn,
            user_query,
            user_repo,
            verification_code_flow,
            password_hasher,
            email_spec,
            username_spec,
            password_spec,
        }
    }

    /// 发送邮箱验证邮件，永远不返回失败以防暴力核验邮箱
    pub async fn send_register_email(&self, email: &str) -> Result<(), CtxError> {
        let email = Email::new(email, &self.email_spec)?;
        self.verification_code_flow
            .send_code(&email, async || {
                self.user_query
                    .exists_by_email(&self.conn, &email)
                    .await
                    .map(|exists| !exists)
                    .map_err(CtxError::from)
            })
            .await;
        Ok(())
    }

    pub async fn register_user(&self, cmd: UserRegisterCmd) -> Result<(), CtxError> {
        let username = Username::new(&cmd.username, &self.username_spec)?;
        let password = RawPassword::new(&cmd.password, &self.password_spec)?;
        let email = Email::new(&cmd.email, &self.email_spec)?;
        let code = cmd.verification_code;

        let business = async || {
            let user = User::register(
                username,
                &password,
                email.clone(),
                self.password_hasher.as_ref(),
            )?;
            self.user_repo
                .insert(&self.conn, user)
                .await
                .inspect_err(|e| error!(error = %e, "repository insert user failed"))?;
            Ok::<_, CtxError>(())
        };

        self.verification_code_flow
            .with_verification_code(&email, &code, business)
            .await
    }
}
