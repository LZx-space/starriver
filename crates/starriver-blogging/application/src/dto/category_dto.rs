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
    use time::OffsetDateTime;
    use uuid::Uuid;

    #[derive(Clone, Serialize)]
    pub struct CategoryDetailDto {
        pub id: Uuid,
        pub name: String,
        pub created_at: OffsetDateTime,
        pub updated_at: OffsetDateTime,
    }
}
