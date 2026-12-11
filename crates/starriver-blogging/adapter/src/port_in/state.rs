use axum::extract::FromRef;
use sea_orm::DatabaseConnection;
use starriver_blogging_application::{
    dto::{
        category_dto::output::CategoryDetailDto,
        post_dto::output::{PostDetailDto, PostExcerptDto},
    },
    port::{category_list_cache::CategoryListKey, post_cache::PostPageKey},
    use_case::{attachment_upload, category, post},
};
use starriver_blogging_domain::attachment::factory::AttachmentFactory;
use starriver_shared_base::{
    config::{Auth, Uploads},
    dto::OffsetPage,
    random::duration_with_jitter,
};
use starriver_shared_infra::{
    cache::DefaultCache, db::DefaultConnection, io::DefaultFileWriterFactory,
    upload_file::DefaultUploadLocationResolver,
};
use std::{sync::Arc, time::Duration};
use uuid::Uuid;

use crate::{
    config::{BloggingConfig, Cache},
    port_out::{
        persistence::{
            attachment_repository::DefaultAttachmentRepository,
            category_query::DefaultCategoryQuery, category_repository::DefaultCategoryRepository,
            post_query::DefaultPostQuery, post_repository::DefaultPostRepository,
        },
        service::{
            attachment_storage::LocalAttachmentStorage, file_type_checker::DefaultFileTypeChecker,
        },
    },
};

type PostCreateInteractor = post::create::CreateInteractor<
    DefaultConnection,
    DefaultPostQuery,
    DefaultPostRepository,
    DefaultCache<PostPageKey, OffsetPage<PostExcerptDto>>,
>;

type PostDeleteInteractor = post::delete::DeleteInteractor<
    DefaultConnection,
    DefaultPostRepository,
    DefaultCache<PostPageKey, OffsetPage<PostExcerptDto>>,
    DefaultCache<Uuid, Option<PostDetailDto>>,
>;

type PostFindInteractor = post::find_by_id::FindInteractor<
    DefaultConnection,
    DefaultPostQuery,
    DefaultCache<Uuid, Option<PostDetailDto>>,
>;

type PostPaginateInteractor = post::paginate::PaginateInteractor<
    DefaultConnection,
    DefaultPostQuery,
    DefaultCache<PostPageKey, OffsetPage<PostExcerptDto>>,
>;

type PostSearchInteractor = post::search::SearchInteractor<DefaultConnection, DefaultPostQuery>;

type PostUpdateInteractor = post::update::UpdateInteractor<
    DefaultConnection,
    DefaultPostRepository,
    DefaultCache<PostPageKey, OffsetPage<PostExcerptDto>>,
    DefaultCache<Uuid, Option<PostDetailDto>>,
>;
///////////////////////////////////////////////////////////////////////////////

type CategoryCreateInteractor = category::create::CategoryCreateInteractor<
    DefaultConnection,
    DefaultCategoryRepository,
    DefaultCache<CategoryListKey, Vec<CategoryDetailDto>>,
>;

type CategoryDeleteInteractor = category::delete::CategoryDeleteInteractor<
    DefaultConnection,
    DefaultCategoryRepository,
    DefaultCache<CategoryListKey, Vec<CategoryDetailDto>>,
>;

type CategoryListInteractor = category::list::CategoryListInteractor<
    DefaultConnection,
    DefaultCategoryQuery,
    DefaultCache<CategoryListKey, Vec<CategoryDetailDto>>,
>;

type CategoryMoveInteractor = category::move_to::CategoryMoveInteractor<
    DefaultConnection,
    DefaultCategoryRepository,
    DefaultCache<CategoryListKey, Vec<CategoryDetailDto>>,
>;

type CategoryRenameInteractor = category::rename::CategoryRenameInteractor<
    DefaultConnection,
    DefaultCategoryRepository,
    DefaultCache<CategoryListKey, Vec<CategoryDetailDto>>,
    DefaultCache<PostPageKey, OffsetPage<PostExcerptDto>>,
    DefaultCache<Uuid, Option<PostDetailDto>>,
>;
//////////////////////////////////////////////////////////////////////////////

type AttachmentInteractor = attachment_upload::AttachmentInteractor<
    DefaultConnection,
    DefaultAttachmentRepository,
    DefaultFileTypeChecker,
    LocalAttachmentStorage<DefaultFileWriterFactory, DefaultUploadLocationResolver>,
>;

/// 应用的各个状态
#[derive(Clone)]
pub struct BloggingState {
    pub auth: Arc<Auth>,
    pub uploads: Arc<Uploads>,
    pub upload_location_resolver: DefaultUploadLocationResolver,
    /////////////////////////////////////////////////////////////////
    pub post_create_interactor: Arc<PostCreateInteractor>,
    pub post_delete_interactor: Arc<PostDeleteInteractor>,
    pub post_find_interactor: Arc<PostFindInteractor>,
    pub post_paginate_interactor: Arc<PostPaginateInteractor>,
    pub post_search_interactor: Arc<PostSearchInteractor>,
    pub post_update_interactor: Arc<PostUpdateInteractor>,
    /////////////////////////////////////////////////////////////////
    pub category_create_interactor: Arc<CategoryCreateInteractor>,
    pub category_delete_interactor: Arc<CategoryDeleteInteractor>,
    pub category_list_interactor: Arc<CategoryListInteractor>,
    pub category_move_interactor: Arc<CategoryMoveInteractor>,
    pub category_rename_interactor: Arc<CategoryRenameInteractor>,
    /////////////////////////////////////////////////////////////////
    pub attachment_interactor: Arc<AttachmentInteractor>,
}

impl BloggingState {
    pub async fn new(
        conn: DatabaseConnection,
        auth: Arc<Auth>,
        uploads: Arc<Uploads>,
        cfg: &BloggingConfig,
    ) -> Result<Self, String> {
        let upload_location_resolver = DefaultUploadLocationResolver::new(uploads.clone());
        let conn = DefaultConnection::new(conn);

        let cache_cfg = &cfg.cache;
        ///////////////////////////////////////////////////////////////////////

        let post_page_cache = DefaultCache::new(
            cache_cfg.post_page_cache_max_capacity,
            cache_jitter_ttl(cache_cfg),
        );
        let post_item_cache = DefaultCache::new(100, cache_jitter_ttl(cache_cfg));

        let post_create_interactor = PostCreateInteractor::new(
            conn.clone(),
            DefaultPostQuery::new(upload_location_resolver.clone()),
            DefaultPostRepository,
            post_page_cache.clone(),
        )
        .into();

        let post_delete_interactor = PostDeleteInteractor::new(
            conn.clone(),
            DefaultPostRepository,
            post_page_cache.clone(),
            post_item_cache.clone(),
        )
        .into();

        let post_find_interactor = PostFindInteractor::new(
            conn.clone(),
            DefaultPostQuery::new(upload_location_resolver.clone()),
            post_item_cache.clone(),
        )
        .into();

        let post_paginate_interactor = PostPaginateInteractor::new(
            conn.clone(),
            DefaultPostQuery::new(upload_location_resolver.clone()),
            post_page_cache.clone(),
        )
        .into();

        let post_search_interactor = PostSearchInteractor::new(
            conn.clone(),
            DefaultPostQuery::new(upload_location_resolver.clone()),
        )
        .into();

        let post_update_interactor = PostUpdateInteractor::new(
            conn.clone(),
            DefaultPostRepository,
            post_page_cache.clone(),
            post_item_cache.clone(),
        )
        .into();
        /////////////////////////////////////////////////////////////////

        let category_list_cache = DefaultCache::new(1, cache_jitter_ttl(cache_cfg));

        let category_create_interactor = CategoryCreateInteractor::new(
            conn.clone(),
            DefaultCategoryRepository,
            category_list_cache.clone(),
        )
        .into();

        let category_delete_interactor = CategoryDeleteInteractor::new(
            conn.clone(),
            DefaultCategoryRepository,
            category_list_cache.clone(),
        )
        .into();

        let category_list_interactor = CategoryListInteractor::new(
            conn.clone(),
            DefaultCategoryQuery,
            category_list_cache.clone(),
        )
        .into();

        let category_move_interactor = CategoryMoveInteractor::new(
            conn.clone(),
            DefaultCategoryRepository,
            category_list_cache.clone(),
        )
        .into();

        let category_rename_interactor = CategoryRenameInteractor::new(
            conn.clone(),
            DefaultCategoryRepository,
            category_list_cache.clone(),
            post_page_cache.clone(),
            post_item_cache.clone(),
        )
        .into();
        /////////////////////////////////////////////////////////////////

        let attachment_storage =
            LocalAttachmentStorage::new(DefaultFileWriterFactory, upload_location_resolver.clone());
        let attachment_interactor = AttachmentInteractor::new(
            conn.clone(),
            DefaultAttachmentRepository,
            AttachmentFactory::new(DefaultFileTypeChecker {}),
            attachment_storage,
        )
        .into();

        Ok(BloggingState {
            auth,
            uploads,
            upload_location_resolver,
            post_create_interactor,
            post_delete_interactor,
            post_find_interactor,
            post_paginate_interactor,
            post_search_interactor,
            post_update_interactor,
            category_create_interactor,
            category_delete_interactor,
            category_list_interactor,
            category_move_interactor,
            category_rename_interactor,
            attachment_interactor,
        })
    }
}

////////////////////////////////////////////////////////////////////

impl FromRef<BloggingState> for Arc<Auth> {
    fn from_ref(input: &BloggingState) -> Self {
        input.auth.clone()
    }
}

fn cache_jitter_ttl(cache_cfg: &Cache) -> Duration {
    duration_with_jitter(
        cache_cfg.base_cache_ttl_sec,
        cache_cfg.base_cache_jitter_sec_range,
    )
}
