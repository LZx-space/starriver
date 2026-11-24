use std::future::Future;

use starriver_shared_base::io::NamedAsyncReader;
use uuid::Uuid;

/// 暂存策略：由用例传入，存储实现不硬编码领域常量。
#[derive(Clone, Copy, Debug)]
pub struct StagingPolicy {
    /// 允许的最大字节数（来自领域 `FileSize::MAX_SIZE`）。
    pub max_size: i64,
    /// 需要回传给领域校验的文件头字节数（来自 `FileTypeChecker::MAGIC_HEADER_MAX_BYTES`）。
    pub header_len: usize,
}

/// 暂存文件句柄：不暴露路径，只暴露 id 与校验所需信息。
#[derive(Clone, Debug)]
pub struct StagedFile {
    id: Uuid,
    size: i64,
    header_prefix: Vec<u8>,
}

impl StagedFile {
    pub fn new(id: Uuid, size: i64, header_prefix: Vec<u8>) -> Self {
        Self {
            id,
            size,
            header_prefix,
        }
    }

    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn size(&self) -> i64 {
        self.size
    }

    pub fn header_prefix(&self) -> &[u8] {
        &self.header_prefix
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AttachmentStorageError {
    #[error("附件大小 {written} 字节超过上限 {max} 字节")]
    TooLarge { written: u64, max: i64 },

    #[error("附件存储失败：{0}")]
    Internal(String),
}

/// 附件字节的出站端口：暂存 -> 定稿 / 丢弃。
///
/// 只负责把字节流落地、原子改名、映射 URL;
/// 内容是否合法（扩展名、魔数、大小上限）由领域判定，策略值通过 [`StagingPolicy`] 传入
pub trait AttachmentStorage {
    /// 写入暂存区，返回不透明句柄；超过 `policy.max_size` 立即中止
    fn stage(
        &self,
        reader: impl NamedAsyncReader,
        policy: StagingPolicy,
    ) -> impl Future<Output = Result<StagedFile, AttachmentStorageError>>;

    /// 将暂存文件原子地落地为 `final_name`，返回可访问 URL
    fn finalize(
        &self,
        staged: &StagedFile,
        final_name: &str,
    ) -> impl Future<Output = Result<String, AttachmentStorageError>>;

    /// 丢弃暂存文件（失败补偿）
    fn discard(&self, staged: &StagedFile) -> impl Future<Output = ()>;
}
