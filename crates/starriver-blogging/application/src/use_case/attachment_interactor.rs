use std::path::Path;

use starriver_blogging_domain::attachment::{
    factory::AttachmentFactory,
    file_type_checker::FileTypeChecker,
    value_object::{ClaimedExtension, FileSize},
};
use starriver_shared_base::{
    db::{Connection, with_transaction},
    io::NamedAsyncReader,
};
use tracing::info;

use crate::{
    dto::attachment_dto::output::AttachmentDto,
    error::CtxError,
    port::{
        attachment_repository::AttachmentRepository,
        attachment_storage::{AttachmentStorage, StagingPolicy},
    },
};

pub struct AttachmentInteractor<Conn, R, FC, AS> {
    conn: Conn,
    repo: R,
    factory: AttachmentFactory<FC>,
    storage: AS,
}

impl<Conn, R, FC, AS> AttachmentInteractor<Conn, R, FC, AS>
where
    Conn: Connection,
    R: AttachmentRepository<Conn::Transaction>,
    FC: FileTypeChecker,
    AS: AttachmentStorage,
{
    pub fn new(conn: Conn, repo: R, factory: AttachmentFactory<FC>, storage: AS) -> Self {
        Self {
            conn,
            repo,
            factory,
            storage,
        }
    }

    pub async fn upload(
        &self,
        async_reader: impl NamedAsyncReader,
    ) -> Result<AttachmentDto, CtxError> {
        let file_name = async_reader.file_name().to_string();
        let claimed_extension = ClaimedExtension::new(
            Path::new(&file_name)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default(),
        )
        .map_err(CtxError::from)?;
        info!(file_name = %file_name, "upload attachment");

        // 1. 文件阶段：暂存到存储后端，不占用数据库事务
        let staged = self
            .storage
            .stage(
                async_reader,
                StagingPolicy {
                    max_size: FileSize::MAX_SIZE,
                    header_len: FC::MAGIC_HEADER_MAX_BYTES,
                },
            )
            .await
            .map_err(CtxError::from)?;

        // 内容校验仍属于领域：存储只回传文件头前缀
        let built = FileSize::new(staged.size())
            .map_err(CtxError::from)
            .and_then(|file_size| {
                self.factory
                    .create(staged.header_prefix(), claimed_extension, file_size)
                    .map_err(CtxError::from)
            });

        let attachment = match built {
            Ok(attachment) => attachment,
            Err(err) => {
                self.storage.discard(&staged).await;
                return Err(err);
            }
        };

        // 2. 数据库阶段：使用事务以能失败时清除文件
        let inserted = with_transaction(&self.conn, async |tx| {
            self.repo
                .insert(tx, attachment)
                .await
                .map_err(CtxError::from)
        })
        .await;

        let attachment = match inserted {
            Ok(attachment) => attachment,
            Err(err) => {
                self.storage.discard(&staged).await;
                return Err(err);
            }
        };

        // 3. 定稿：提交后才对外可见
        let file_name = attachment.file_name();
        let url = self
            .storage
            .finalize(&staged, &file_name)
            .await
            .map_err(CtxError::from)?;

        Ok(AttachmentDto {
            id: *attachment.id(),
            file_name,
            url,
        })
    }
}
