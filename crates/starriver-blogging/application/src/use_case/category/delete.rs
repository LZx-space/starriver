use starriver_shared_base::authentication::principal::DefaultUser;
use starriver_shared_base::cache::Cache;
use starriver_shared_base::db::{Connection, Revision, with_transaction};
use tracing::info;
use uuid::Uuid;

use crate::dto::category_dto::output::CategoryDetailDto;
use crate::error::CtxError;
use crate::port::category_list_cache::CategoryListKey;
use crate::port::category_list_repository::CategoryListRepository;

pub struct CategoryDeleteInteractor<Conn, R, C> {
    conn: Conn,
    repo: R,
    cache: C,
}

impl<Conn, R, C> CategoryDeleteInteractor<Conn, R, C>
where
    Conn: Connection,
    R: CategoryListRepository<Conn::Transaction>,
    C: Cache<CategoryListKey, Vec<CategoryDetailDto>>,
{
    pub fn new(conn: Conn, repo: R, cache: C) -> Self {
        Self { conn, repo, cache }
    }

    pub async fn delete(&self, operator: DefaultUser, id: Uuid) -> Result<(), CtxError> {
        info!(
            user_id = %operator.id,
            category_id = %id,
            "deleting category"
        );
        with_transaction(&self.conn, async |tx| {
            let mut category_list = self.repo.load(tx).await?;
            let original = category_list.clone();
            category_list.remove(id)?;
            self.repo
                .save(tx, Revision::new(original, category_list))
                .await?;
            Ok::<_, CtxError>(())
        })
        .await?;
        // 提交成功后，缓存需要失效
        self.cache.invalidate_all();
        Ok(())
    }
}
