use starriver_blogging_domain::shared_error::DomainError;
use starriver_shared_base::{
    db::TxError,
    error::RepositoryError,
    io::{AsyncReaderError, AsyncWriterError},
};
use thiserror::Error;
use tracing::error;

use crate::port::attachment_storage::AttachmentStorageError;

#[derive(Debug, Error)]
pub enum CtxError {
    /// 输入校验失败（标题/内容为空或过长、附件扩展名或大小非法等）
    #[error("输入无效：{0}")]
    InvalidInput(String),

    /// 资源不存在
    #[error("资源不存在：{0}")]
    NotFound(String),

    /// 资源冲突（唯一约束冲突）
    #[error("资源冲突：{0}")]
    Conflict(String),

    /// 请求体/上传内容超出大小限制
    #[error("请求体过大：{0}")]
    PayloadTooLarge(String),

    /// 内部错误（基础设施故障，不暴露细节给客户端）
    #[error("内部服务器错误")]
    Internal,
}

impl CtxError {
    /// 基础设施错误：带操作上下文记录日志后转为 Internal，细节不向客户端暴露
    pub fn internal(context: &str, e: impl std::fmt::Display) -> Self {
        error!(context=%context, error=%e, "operation failed");
        CtxError::Internal
    }
}

///////////////////////////////////////////

impl From<DomainError> for CtxError {
    fn from(e: DomainError) -> Self {
        match e {
            // 输入类 → InvalidInput
            DomainError::PostCategoryIsNone
            | DomainError::PostContentIsEmpty
            | DomainError::PostTitleIsEmpty
            | DomainError::PostTitleTooLong(_)
            | DomainError::PostCategoryTooLong(_)
            | DomainError::PostContentTooLong(_)
            | DomainError::AttachmentExtensionInvalid(_)
            | DomainError::AttachmentFileSizeInvalid(_)
            | DomainError::CategoryNameDuplicate
            | DomainError::CategoryNotFound(_)
            | DomainError::DisplayOrderInvalid
            | DomainError::CategoryLimitExceeded => CtxError::InvalidInput(e.to_string()),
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

impl From<AsyncReaderError> for CtxError {
    fn from(value: AsyncReaderError) -> Self {
        match value {
            AsyncReaderError::TooLarge => CtxError::PayloadTooLarge(
                "Uploaded payload exceeds the maximum allowed size".to_string(),
            ),
            other => {
                error!(error=%other, "IO error");
                CtxError::Internal
            }
        }
    }
}

impl From<AsyncWriterError> for CtxError {
    fn from(value: AsyncWriterError) -> Self {
        error!(error=%value, "IO error");
        CtxError::Internal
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

impl From<AttachmentStorageError> for CtxError {
    fn from(e: AttachmentStorageError) -> Self {
        match e {
            AttachmentStorageError::TooLarge { written, max } => {
                CtxError::PayloadTooLarge(format!(
                    "Attachment size {written} bytes exceeds the maximum allowed size of {max} bytes"
                ))
            }
            AttachmentStorageError::Internal(detail) => {
                CtxError::internal("attachment storage", detail)
            }
        }
    }
}
