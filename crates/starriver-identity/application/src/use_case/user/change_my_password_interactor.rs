use std::sync::Arc;

use starriver_identity_domain::{
    password_encoder::PasswordEncoder,
    user::{
        policy::BadPasswordPolicy,
        specification::{PasswordSpec, UsernameSpec},
        value_object::{RawPassword, Username},
    },
};
use starriver_shared_base::db::{Connection, Revision};
use time::OffsetDateTime;
use tracing::warn;

use crate::{
    dto::user_dto::input::ChangeMyPasswordCmd,
    error::CtxError,
    port::{security_event_port::SecurityEventPort, user_repository::UserRepository},
};

pub struct ChangeMyPasswordInteractor<Conn, UR, SEP, PE> {
    conn: Conn,
    user_repo: UR,
    security_event_port: SEP,
    password_policy: Arc<BadPasswordPolicy>,
    password_encoder: Arc<PE>,
    username_spec: Arc<UsernameSpec>,
    password_spec: Arc<PasswordSpec>,
}

impl<Conn, UR, SEP, PE> ChangeMyPasswordInteractor<Conn, UR, SEP, PE>
where
    Conn: Connection,
    UR: UserRepository<Conn>,
    SEP: SecurityEventPort<Conn> + Sync,
    PE: PasswordEncoder + Send + Sync,
{
    /// 新建
    pub fn new(
        conn: Conn,
        user_repo: UR,
        security_event_port: SEP,
        password_policy: Arc<BadPasswordPolicy>,
        password_encoder: Arc<PE>,
        username_spec: Arc<UsernameSpec>,
        password_spec: Arc<PasswordSpec>,
    ) -> Self {
        Self {
            conn,
            user_repo,
            security_event_port,
            password_policy,
            password_encoder,
            username_spec,
            password_spec,
        }
    }

    /// change password for authenticated user
    pub async fn change_my_password(
        &self,
        username: &str,
        cmd: ChangeMyPasswordCmd,
    ) -> Result<(), CtxError> {
        if cmd.new_password != cmd.new_password_confirm {
            return Err(CtxError::InvalidInput(
                "New password and confirmation do not match".to_string(),
            ));
        }
        let username = &Username::new(username, &self.username_spec)?;
        let new_password = &RawPassword::new(&cmd.new_password, self.password_spec.as_ref())?;

        let mut user = self
            .user_repo
            .find_by_username(&self.conn, username)
            .await?
            .ok_or(CtxError::NotFound(format!(
                "User [{}] not found",
                username.as_str()
            )))?;

        let original = user.clone();
        let result = user.change_my_password(
            cmd.cur_password.as_str(),
            new_password,
            self.password_policy.as_ref(),
            self.password_encoder.as_ref(),
            OffsetDateTime::now_utc(),
        );
        let events = user.take_events();
        self.user_repo
            .update(&self.conn, Revision::new(original, user))
            .await?;
        if !events.is_empty()
            && let Err(e) = self
                .security_event_port
                .insert_many(&self.conn, events)
                .await
        {
            warn!(username = %username.as_str(), err = %e, "insert user security events failed");
        };

        result.map_err(CtxError::from)
    }
}
