pub mod input {
    use serde::Deserialize;
    use starriver_blogging_domain::category::value_object::Position;
    use uuid::Uuid;
    use validator::{Validate, ValidationErrors};

    #[derive(Deserialize, Validate)]
    pub struct CreateOrRenameCategoryCmd {
        pub name: String,
    }

    #[derive(Deserialize)]
    #[serde(tag = "type", rename_all = "snake_case")]
    pub enum MovePositionCmd {
        Start,
        Before { id: Uuid },
        After { id: Uuid },
    }

    impl From<MovePositionCmd> for Position {
        fn from(dto: MovePositionCmd) -> Self {
            match dto {
                MovePositionCmd::Start => Position::Start,
                MovePositionCmd::Before { id } => Position::Before(id),
                MovePositionCmd::After { id } => Position::After(id),
            }
        }
    }

    impl Validate for MovePositionCmd {
        fn validate(&self) -> Result<(), ValidationErrors> {
            Ok(())
        }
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
            let (id, name, ..) = value.into_parts();
            Self {
                id,
                name: name.into_inner(),
            }
        }
    }
}
