use std::collections::HashMap;

use sea_orm::{
    ActiveModelTrait,
    ActiveValue::{NotSet, Set, Unchanged},
    ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter,
};
use starriver_blogging_application::port::category_list_repository::CategoryListRepository;
use starriver_blogging_domain::category::entity::{Category, CategoryList};
use starriver_shared_base::{
    db::{Executor, Revision},
    error::RepositoryError,
};
use starriver_shared_infra::error_mapping::db_2_repo_error;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::port_out::persistence::po::category_po::{ActiveModel, Column, Entity};

pub struct DefaultCategoryRepository;

impl<T> CategoryListRepository<T> for DefaultCategoryRepository
where
    T: Executor + ConnectionTrait,
{
    async fn load(&self, conn: &T) -> Result<CategoryList, RepositoryError> {
        let categories = Entity::find()
            .all(conn)
            .await
            .map_err(db_2_repo_error)?
            .into_iter()
            .map(|e| Category::from_persisted(e.id, e.name, e.display_order))
            .collect();
        Ok(CategoryList::from_persisted(categories))
    }

    async fn save(
        &self,
        conn: &T,
        category_list: Revision<CategoryList>,
    ) -> Result<(), RepositoryError> {
        let (original, modified) = category_list.into_parts();
        let CategoryChanges {
            added,
            mut updated,
            deleted,
        } = diff(original, modified);

        let now = OffsetDateTime::now_utc();

        ///// 目前从用例来说无论增删改都只作用单个实例 //////////////////////////////////////////////////////

        // 新增
        if !added.is_empty() {
            Entity::insert_many(added.into_iter().map(|c| {
                let (id, name, order) = c.into_parts();
                ActiveModel {
                    id: Set(id),
                    name: Set(name.into_inner()),
                    display_order: Set(order.into_inner()),
                    created_at: Set(now),
                    updated_at: Set(now),
                }
            }))
            .exec(conn)
            .await
            .map_err(db_2_repo_error)?;
        }

        // 修改，增删改虽然仅针对单个实例，但是重排可能会修改所有实例的`display_order`
        updated.sort_by_key(|c| *c.id());
        for c in updated {
            let (id, name, order) = c.into_parts();
            ActiveModel {
                id: Unchanged(id),
                name: Set(name.into_inner()),
                display_order: Set(order.into_inner()),
                created_at: NotSet,
                updated_at: Set(now),
            }
            .update(conn)
            .await
            .map_err(db_2_repo_error)?;
        }

        // 删除
        if !deleted.is_empty() {
            Entity::delete_many()
                .filter(Column::Id.is_in(deleted))
                .exec(conn)
                .await
                .map_err(db_2_repo_error)?;
        }

        Ok(())
    }
}

/// `modified` 相对 `original` 的变更；未变动的元素在 diff 过程中被丢弃。
struct CategoryChanges {
    added: Vec<Category>,
    updated: Vec<Category>,
    deleted: Vec<Uuid>,
}

/// O(n + m)，零克隆：两个聚合按值消费，元素直接 move 进索引/结果。
fn diff(original: CategoryList, modified: CategoryList) -> CategoryChanges {
    let original_categories = original.into_parts();
    let modified_categories = modified.into_parts();

    // 原表按 id 建索引；每命中一次就 remove，剩下的自然是被删的
    let mut remaining: HashMap<Uuid, Category> = original_categories
        .into_iter()
        .map(|c| (*c.id(), c))
        .collect();

    let mut added = Vec::new();
    let mut updated = Vec::new();

    for cat in modified_categories {
        match remaining.remove(cat.id()) {
            // 原表里没有 → 新增
            None => added.push(cat),

            // id 对上但内容变了 → 修改
            Some(old) if old != cat => updated.push(cat),

            // id 对上且内容一样 → 未变动，丢弃
            Some(_) => {}
        }
    }

    CategoryChanges {
        added,
        updated,
        deleted: remaining.into_keys().collect(),
    }
}
