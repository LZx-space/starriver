use starriver_blogging_domain::post::value_object::{Content, Title};
use starriver_shared_base::{
    authentication::principal::DefaultUser,
    cache::Cache,
    db::{Connection, Revision, with_transaction},
    dto::OffsetPage,
};
use time::OffsetDateTime;
use tracing::info;
use uuid::Uuid;

use crate::{
    dto::post_dto::{
        input::SaveOrUpdatePostCmd,
        output::{PostDetailDto, PostExcerptDto},
    },
    error::CtxError,
    port::{post_cache::PostPageKey, post_repository::PostRepository},
};

pub struct UpdateInteractor<Conn, PR, PC, IC> {
    conn: Conn,
    post_repo: PR,
    page_cache: PC,
    item_cache: IC,
}

impl<Conn, PR, PC, IC> UpdateInteractor<Conn, PR, PC, IC>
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

    pub async fn update(
        &self,
        operator: DefaultUser,
        id: Uuid,
        cmd: SaveOrUpdatePostCmd,
    ) -> Result<(), CtxError> {
        info!(
            user_id = %operator.id,
            post_id = %id,
            "updating post"
        );

        with_transaction(&self.conn, async |tx| {
            let mut post = self
                .post_repo
                .find_by_id(tx, id)
                .await?
                .ok_or_else(|| CtxError::NotFound(format!("Post [{}] not found", id)))?;
            let original = post.clone();

            let title = Title::new(cmd.title)?;
            let content = Content::new(cmd.content)?;
            post.update(title, content, cmd.category_id, cmd.attachments);
            if cmd.publish {
                post.publish(OffsetDateTime::now_utc)?;
            } else {
                post.draft();
            }

            self.post_repo
                .update(tx, Revision::new(original, post))
                .await
                .map_err(CtxError::from)
        })
        .await?;

        // 提交成功后，清除所有帖子缓存
        self.page_cache.invalidate_all();
        self.item_cache.invalidate(&id).await;
        Ok(())
    }
}
