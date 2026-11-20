use derive_getters::{Dissolve, Getters};
use serde::Serialize;
use uuid::Uuid;

use crate::category::value_object::CategoryName;

#[derive(Clone, Debug, Getters, Dissolve, PartialEq, Eq, Serialize)]
#[dissolve(rename = "into_parts")]
pub struct Category {
    id: Uuid,
    name: CategoryName,
}

impl Category {
    pub fn new(name: CategoryName) -> Self {
        Self {
            id: Uuid::now_v7(),
            name,
        }
    }

    pub fn from_persisted(id: Uuid, name: String) -> Self {
        let name = CategoryName::from_persisted(name);
        Self { id, name }
    }

    pub fn update(&mut self, name: CategoryName) {
        self.name = name;
    }
}
