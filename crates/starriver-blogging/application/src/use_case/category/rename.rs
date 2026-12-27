use starriver_blogging_domain::category::value_object::CategoryName;
use starriver_shared_base::authentication::principal::DefaultUser;
use starriver_shared_base::cache::{Cache, Invalidator};
use starriver_shared_base::db::{Connection, Revision, with_transaction};
use tracing::info;
use uuid::Uuid;

use crate::dto::category_dto::output::CategoryDetailDto;
use crate::error::CtxError;
use crate::port::category_list_cache::CategoryListKey;
use crate::port::category_list_repository::CategoryListRepository;
use crate::port::post_cache::PostPageKey;

pub struct CategoryRenameInteractor<Conn, R, C, PPI, PII> {
    conn: Conn,
    repo: R,
    cache: C,
    post_page_cache_invalidator: PPI,
    post_item_cache_invalidator: PII,
}

impl<Conn, R, C, PPI, PII> CategoryRenameInteractor<Conn, R, C, PPI, PII>
where
    Conn: Connection,
    R: CategoryListRepository<Conn::Transaction>,
    C: Cache<CategoryListKey, Vec<CategoryDetailDto>>,
    PPI: Invalidator<PostPageKey>,
    PII: Invalidator<Uuid>,
{
    pub fn new(
        conn: Conn,
        repo: R,
        cache: C,
        post_page_cache_invalidator: PPI,
        post_item_cache_invalidator: PII,
    ) -> Self {
        Self {
            conn,
            repo,
            cache,
            post_page_cache_invalidator,
            post_item_cache_invalidator,
        }
    }

    pub async fn rename(
        &self,
        operator: DefaultUser,
        id: Uuid,
        name: String,
    ) -> Result<(), CtxError> {
        info!(
            user_id = %operator.id,
            category_id = %id,
            "updating category name"
        );
        let name = CategoryName::new(&name)?;
        with_transaction(&self.conn, async |tx| {
            let mut category_list = self.repo.load(tx).await?;
            let original = category_list.clone();
            category_list.rename(id, name)?;
            self.repo
                .save(tx, Revision::new(original, category_list))
                .await?;
            Ok::<_, CtxError>(())
        })
        .await?;

        // 提交成功后，缓存需要失效
        self.cache.invalidate_all();
        self.post_page_cache_invalidator.invalidate_all();
        self.post_item_cache_invalidator.invalidate_all();
        Ok(())
    }
}
