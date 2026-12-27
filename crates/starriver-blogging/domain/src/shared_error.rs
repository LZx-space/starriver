use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("博文标题不能为空")]
    PostTitleIsEmpty,

    #[error("博文标题太长：{0}")]
    PostTitleTooLong(String),

    #[error("博文内容不能为空")]
    PostContentIsEmpty,

    #[error("博文内容太长：{0}")]
    PostContentTooLong(String),

    #[error("分类名称不能为空")]
    PostCategoryIsNone,

    #[error("分类名称太长：{0}")]
    PostCategoryTooLong(String),

    #[error("不允许的附件类型：{0}")]
    AttachmentExtensionInvalid(String),

    #[error("附件大小超出限制：{0}")]
    AttachmentFileSizeInvalid(i64),

    #[error("分类的显式顺序违规")]
    DisplayOrderInvalid,

    #[error("分类的名称重复")]
    CategoryNameDuplicate,

    #[error("分类的不存在：{0}")]
    CategoryNotFound(Uuid),

    #[error("分类数量超过限制")]
    CategoryLimitExceeded,
}
