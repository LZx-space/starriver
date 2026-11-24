use starriver_blogging_application::port::attachment_storage::{
    AttachmentStorage, AttachmentStorageError, StagedFile, StagingPolicy,
};
use starriver_shared_base::{
    io::{
        CopyStreamError, FileAsyncWriter, FileWriterFactory, NamedAsyncReader,
        copy_stream_with_hook,
    },
    upload_file::UploadLocationResolver,
};
use tracing::{info, warn};
use uuid::Uuid;

/// 本地文件系统实现：暂存目录写入 + 原子 rename 定稿。
pub struct LocalAttachmentStorage<FWF, ULR> {
    writer_factory: FWF,
    location: ULR,
}

impl<FWF, ULR> LocalAttachmentStorage<FWF, ULR> {
    pub fn new(writer_factory: FWF, location: ULR) -> Self {
        Self {
            writer_factory,
            location,
        }
    }
}

impl<FWF, ULR> AttachmentStorage for LocalAttachmentStorage<FWF, ULR>
where
    FWF: FileWriterFactory,
    ULR: UploadLocationResolver,
{
    async fn stage(
        &self,
        mut reader: impl NamedAsyncReader,
        policy: StagingPolicy,
    ) -> Result<StagedFile, AttachmentStorageError> {
        let upload_id = Uuid::now_v7();
        let temp_file_path = self.location.temp_file_path(&upload_id);
        info!(temp_file_path = ?temp_file_path, "attachment staging");

        let mut writer = self
            .writer_factory
            .create(&temp_file_path)
            .await
            .map_err(|e| AttachmentStorageError::Internal(e.to_string()))?;

        let mut buf = [0u8; 8 * 1024];
        let mut header_prefix = vec![0u8; policy.header_len];
        let mut header_filled = 0usize;

        let copy_result =
            copy_stream_with_hook(&mut reader, &mut writer, &mut buf, |chunk, written| {
                if header_filled < policy.header_len {
                    let remaining = policy.header_len - header_filled;
                    let to_copy = chunk.len().min(remaining);
                    header_prefix[header_filled..header_filled + to_copy]
                        .copy_from_slice(&chunk[..to_copy]);
                    header_filled += to_copy;
                }

                if written as i64 + chunk.len() as i64 > policy.max_size {
                    return Err(AttachmentStorageError::TooLarge {
                        written: written + chunk.len() as u64,
                        max: policy.max_size,
                    });
                }
                Ok(())
            })
            .await;

        let total = match copy_result {
            Ok(total) => total,
            Err(e) => {
                if let Err(cleanup) = writer.remove().await {
                    warn!(
                        error = %cleanup,
                        temp_file_path = ?temp_file_path,
                        "failed to remove staged attachment after copy error"
                    );
                }
                return Err(match e {
                    CopyStreamError::Reader(e) => AttachmentStorageError::Internal(e.to_string()),
                    CopyStreamError::Writer(e) => AttachmentStorageError::Internal(e.to_string()),
                    CopyStreamError::Hook(e) => e,
                });
            }
        };

        Ok(StagedFile::new(upload_id, total as i64, header_prefix))
    }

    async fn finalize(
        &self,
        staged: &StagedFile,
        final_name: &str,
    ) -> Result<String, AttachmentStorageError> {
        let temp_file_path = self.location.temp_file_path(&staged.id());
        let final_path = self.location.file_path(final_name);

        if let Err(e) = tokio::fs::rename(&temp_file_path, &final_path).await {
            warn!(
                error = %e,
                temp_file_path = ?temp_file_path,
                final_path = ?final_path,
                "attachment finalize failed; orphan temp file + db record"
            );
            return Err(AttachmentStorageError::Internal(e.to_string()));
        }

        Ok(self.location.url(final_name))
    }

    async fn discard(&self, staged: &StagedFile) {
        let temp_file_path = self.location.temp_file_path(&staged.id());
        if let Err(e) = tokio::fs::remove_file(&temp_file_path).await {
            warn!(
                error = %e,
                temp_file_path = ?temp_file_path,
                "failed to remove staged attachment"
            );
        }
    }
}
