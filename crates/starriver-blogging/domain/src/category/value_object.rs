use ammonia::clean;
use serde::Serialize;

use crate::shared_error::DomainError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategoryName(String);

impl CategoryName {
    pub fn new(name: &str) -> Result<Self, DomainError> {
        const MAX_LENGTH: usize = 10; // same with table ddl

        let name = name.trim();
        if name.is_empty() {
            return Err(DomainError::PostCategoryIsNone);
        }
        let name = clean(name);
        if name.chars().count() > MAX_LENGTH {
            return Err(DomainError::PostCategoryTooLong(name));
        }
        Ok(Self(name))
    }

    pub fn from_persisted(name: String) -> Self {
        Self(name)
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}
