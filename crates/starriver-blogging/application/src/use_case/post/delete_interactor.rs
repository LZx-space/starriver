use starriver_shared_base::{
    authentication::principal::DefaultUser,
    cache::Cache,
    db::{Connection, with_transaction},
    dto::OffsetPage,
};
use tracing::info;
use uuid::Uuid;

use crate::{
    dto::post_dto::output::{PostDetailDto, PostExcerptDto},
    error::CtxError,
    port::{post_cache::PostPageKey, post_repository::PostRepository},
};

pub struct DeleteInteractor<Conn, PR, PC, IC> {
    conn: Conn,
    post_repo: PR,
    page_cache: PC,
    item_cache: IC,
}

impl<Conn, PR, PC, IC> DeleteInteractor<Conn, PR, PC, IC>
where
    Conn: Connection,
    PR: PostRepository<Conn::Transaction>,
    PC: Cache<PostPageKey, OffsetPage<PostExcerptDto>>,
    IC: Cache<Uuid, Option<PostDetailDto>>,
{
    /// 新建
    pub fn new(conn: Conn, post_repo: PR, page_cache: PC, item_cache: IC) -> Self {
        Self {
            conn,
            post_repo,
            page_cache,
            item_cache,
        }
    }

    pub async fn delete_by_id(&self, operator: DefaultUser, id: Uuid) -> Result<bool, CtxError> {
        info!(
            user_id = %operator.id,
            post_id = %id,
            "deleting post"
        );

        // 帖子与附件关联的删除必须同属一个事务
        let deleted = with_transaction(&self.conn, async |tx| {
            self.post_repo.delete(tx, id).await.map_err(CtxError::from)
        })
        .await?;

        if deleted {
            self.page_cache.invalidate_all();
            self.item_cache.invalidate(&id).await;
        }
        Ok(deleted)
    }
}
