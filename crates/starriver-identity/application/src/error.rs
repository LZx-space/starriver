use starriver_identity_domain::error::DomainError;
use starriver_shared_base::{db::TxError, error::RepositoryError};
use thiserror::Error;
use tracing::error;

/// 应用上下文错误，包含所有可能的错误类型
#[derive(Debug, Error)]
pub enum CtxError {
    /// 输入校验失败（用户名格式、密码强度、邮箱格式等）
    #[error("输入无效：{0}")]
    InvalidInput(String),

    /// 认证失败（密码错误、用户锁定、禁用）
    #[error("认证失败：{0}")]
    AuthenticationFailed(String),

    /// 资源不存在
    #[error("资源不存在：{0}")]
    NotFound(String),

    /// 资源冲突（重复注册等）
    #[error("资源冲突：{0}")]
    Conflict(String),

    /// 内部错误（基础设施故障，不暴露细节给客户端）
    #[error("内部服务器错误")]
    Internal,
}

impl CtxError {
    /// 基础设施错误：带操作上下文记录日志后转为 Internal，细节不向客户端暴露
    pub fn internal(context: &str, err: impl std::fmt::Display) -> Self {
        error!(context=%context, error=%err, "operation failed");
        CtxError::Internal
    }
}

#[derive(Debug, Error)]
pub enum EmailVerificationError {
    #[error("创建邮件客户端失败：{0}")]
    BuildClientError(String),
    #[error("发送验证码失败：{0}")]
    SendCodeError(String),
}

///////////////////////////////////////////

impl From<EmailVerificationError> for CtxError {
    fn from(e: EmailVerificationError) -> Self {
        error!(error=%e, "email verification error");
        CtxError::Internal
    }
}

impl From<DomainError> for CtxError {
    fn from(e: DomainError) -> Self {
        match e {
            // 输入类 → InvalidInput
            DomainError::InvalidUsernameFormat
            | DomainError::InvalidEmailFormat
            | DomainError::InvalidPasswordFormat
            | DomainError::SamePassword => CtxError::InvalidInput(e.to_string()),

            // 认证类 → AuthenticationFailed
            DomainError::BadPassword
            | DomainError::UserLocked
            | DomainError::UserDisabled
            | DomainError::UserDeleted => CtxError::AuthenticationFailed(e.to_string()),
            // 密码编码/校验是内部问题
            DomainError::PasswordHashing(_) | DomainError::PasswordVerification(_) => {
                error!(error=%e, "password encoding error");
                CtxError::Internal
            }
        }
    }
}

impl From<RepositoryError> for CtxError {
    fn from(e: RepositoryError) -> Self {
        match e {
            RepositoryError::NotFound(_) => CtxError::NotFound(e.to_string()),
            RepositoryError::Conflict(_) => CtxError::Conflict(e.to_string()),
            RepositoryError::ReferenceViolation(detail)
            | RepositoryError::InvalidData { detail } => CtxError::InvalidInput(detail),
            // 其他基础设施错误不暴露细节
            _ => {
                error!(error=%e, "database error");
                CtxError::Internal
            }
        }
    }
}

impl TxError for CtxError {
    fn from_tx_error(operation: &'static str, err: &dyn std::error::Error) -> Self {
        error!(operation, error = %err, source = ?err.source(), "transaction failed");
        CtxError::Internal
    }

    fn on_rollback_error(err: &dyn std::error::Error) {
        error!(error = %err, "rollback failed");
    }
}
