use starriver_blogging_domain::category::value_object::{CategoryName, Position};
use starriver_shared_base::authentication::principal::DefaultUser;
use starriver_shared_base::cache::Cache;
use starriver_shared_base::db::{Connection, Revision, with_transaction};
use tracing::info;

use crate::dto::category_dto::output::{CategoryDetailDto, CategoryDto};
use crate::error::CtxError;
use crate::port::category_list_cache::CategoryListKey;
use crate::port::category_list_repository::CategoryListRepository;

pub struct CategoryCreateInteractor<Conn, R, C> {
    conn: Conn,
    repo: R,
    cache: C,
}

impl<Conn, R, C> CategoryCreateInteractor<Conn, R, C>
where
    Conn: Connection,
    R: CategoryListRepository<Conn::Transaction>,
    C: Cache<CategoryListKey, Vec<CategoryDetailDto>>,
{
    pub fn new(conn: Conn, repo: R, cache: C) -> Self {
        Self { conn, repo, cache }
    }

    pub async fn create(
        &self,
        operator: DefaultUser,
        name: String,
    ) -> Result<CategoryDto, CtxError> {
        info!(
            user_id = %operator.id,
            category_name = %name,
            "creating category"
        );
        let name = CategoryName::new(&name)?;
        let created = with_transaction(&self.conn, async |tx| {
            let mut category_list = self.repo.load(tx).await?;
            let original = category_list.clone();
            let created = category_list.add(name, Position::Start)?.into();
            self.repo
                .save(tx, Revision::new(original, category_list))
                .await?;
            Ok::<_, CtxError>(created)
        })
        .await?;

        // 提交成功后，缓存需要失效
        self.cache.invalidate_all();
        Ok(created)
    }
}
