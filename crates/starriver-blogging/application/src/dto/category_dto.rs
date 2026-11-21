pub mod input {
    use serde::Deserialize;
    use validator::Validate;

    #[derive(Debug, Deserialize, Validate)]
    pub struct CreateOrUpdateCategoryCmd {
        pub name: String,
    }
}

pub mod output {
    use serde::Serialize;
    use starriver_blogging_domain::category::entity::Category;
    use time::OffsetDateTime;
    use uuid::Uuid;

    #[derive(Clone, Serialize)]
    pub struct CategoryDetailDto {
        pub id: Uuid,
        pub name: String,
        pub created_at: OffsetDateTime,
        pub updated_at: OffsetDateTime,
    }

    #[derive(Clone, Serialize)]
    pub struct CategoryDto {
        pub id: Uuid,
        pub name: String,
    }

    impl From<Category> for CategoryDto {
        fn from(value: Category) -> Self {
            let (id, name) = value.into_parts();
            Self {
                id,
                name: name.into_inner(),
            }
        }
    }
}
