use starriver_blogging_domain::post::{
    entity::Post,
    value_object::{Content, Title},
};
use starriver_shared_base::{
    authentication::principal::DefaultUser,
    cache::Cache,
    db::{Connection, with_transaction},
    dto::OffsetPage,
};
use time::OffsetDateTime;
use tracing::error;

use crate::{
    dto::post_dto::{
        input::SaveOrUpdatePostCmd,
        output::{PostDetailDto, PostExcerptDto},
    },
    error::CtxError,
    port::{post_cache::PostPageKey, post_query::PostQuery, post_repository::PostRepository},
};

pub struct CreateInteractor<Conn, Q, PR, PC> {
    conn: Conn,
    query: Q,
    post_repo: PR,
    page_cache: PC,
}

impl<Conn, Q, PR, PC> CreateInteractor<Conn, Q, PR, PC>
where
    Conn: Connection,
    Q: PostQuery<Conn>,
    PR: PostRepository<Conn::Transaction>,
    PC: Cache<PostPageKey, OffsetPage<PostExcerptDto>>,
{
    /// 新建
    pub fn new(conn: Conn, query: Q, post_repo: PR, page_cache: PC) -> Self {
        Self {
            conn,
            query,
            post_repo,
            page_cache,
        }
    }

    pub async fn create(
        &self,
        author: DefaultUser,
        cmd: SaveOrUpdatePostCmd,
    ) -> Result<PostDetailDto, CtxError> {
        let title = Title::new(cmd.title)?;
        let content = Content::new(cmd.content)?;
        let mut post = Post::new(title, content, author.id, cmd.category_id, cmd.attachments);
        if cmd.publish {
            post.publish(OffsetDateTime::now_utc)?;
        }

        // post_repo.add() 包含 post 与附件关联的写入，需事务
        let created = with_transaction(&self.conn, async |tx| {
            self.post_repo.add(tx, post).await.map_err(CtxError::from)
        })
        .await?;

        // 提交成功后，清除帖子分页缓存
        self.page_cache.invalidate_all();

        let (id, ..) = created.into_parts();
        self.query
            .find_detail(&self.conn, id)
            .await
            .map_err(|e| CtxError::internal("find post failed", e))?
            .ok_or_else(|| {
                error!(post_id = %id, "created post not found on read-back");
                CtxError::Internal
            })
    }
}
