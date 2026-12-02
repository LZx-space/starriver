use starriver_blogging_domain::category::entity::CategoryList;
use starriver_shared_base::{
    db::{Executor, Revision},
    error::RepositoryError,
};

pub trait CategoryListRepository<T: Executor> {
    fn load(&self, conn: &T) -> impl Future<Output = Result<CategoryList, RepositoryError>> + Send;

    fn save(
        &self,
        conn: &T,
        category_list: Revision<CategoryList>,
    ) -> impl Future<Output = Result<(), RepositoryError>> + Send;
}
