use crate::port_out::persistence::po::category_po::{Column, Entity};
use sea_orm::{ConnectionTrait, EntityTrait, QueryOrder};
use starriver_blogging_application::{
    dto::category_dto::output::CategoryDetailDto, port::category_list_query::CategoryQuery,
};
use starriver_shared_base::{db::Executor, error::RepositoryError};
use starriver_shared_infra::error_mapping::db_2_repo_error;

pub struct DefaultCategoryQuery;

impl<T> CategoryQuery<T> for DefaultCategoryQuery
where
    T: Executor + ConnectionTrait,
{
    async fn list(&self, conn: &T) -> Result<Vec<CategoryDetailDto>, RepositoryError> {
        Entity::find()
            .order_by_asc(Column::DisplayOrder)
            .all(conn)
            .await
            .map_err(db_2_repo_error)
            .map(|v| {
                v.into_iter()
                    .map(|e| CategoryDetailDto {
                        id: e.id,
                        name: e.name,
                        created_at: e.created_at,
                        updated_at: e.updated_at,
                    })
                    .collect()
            })
    }
}
