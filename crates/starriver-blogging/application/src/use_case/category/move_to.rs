use starriver_blogging_domain::category::value_object::Position;
use starriver_shared_base::authentication::principal::DefaultUser;
use starriver_shared_base::cache::Cache;
use starriver_shared_base::db::{Connection, Revision, with_transaction};
use tracing::info;
use uuid::Uuid;

use crate::dto::category_dto::input::MovePositionCmd;
use crate::dto::category_dto::output::CategoryDetailDto;
use crate::error::CtxError;
use crate::port::category_list_cache::CategoryListKey;
use crate::port::category_list_repository::CategoryListRepository;

pub struct CategoryMoveInteractor<Conn, R, C> {
    conn: Conn,
    repo: R,
    cache: C,
}

impl<Conn, R, C> CategoryMoveInteractor<Conn, R, C>
where
    Conn: Connection,
    R: CategoryListRepository<Conn::Transaction>,
    C: Cache<CategoryListKey, Vec<CategoryDetailDto>>,
{
    pub fn new(conn: Conn, repo: R, cache: C) -> Self {
        Self { conn, repo, cache }
    }

    pub async fn move_to(
        &self,
        operator: DefaultUser,
        id: Uuid,
        pos: MovePositionCmd,
    ) -> Result<(), CtxError> {
        info!(
            user_id = %operator.id,
            category_id = %id,
            "updating category position"
        );
        with_transaction(&self.conn, async |tx| {
            let mut category_list = self.repo.load(tx).await?;
            let original = category_list.clone();
            category_list.move_to(id, Position::from(pos))?;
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
