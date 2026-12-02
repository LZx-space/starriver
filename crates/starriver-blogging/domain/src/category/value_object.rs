use ammonia::clean;
use uuid::Uuid;

use crate::shared_error::DomainError;

#[derive(Clone, PartialEq, Eq)]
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

#[derive(Clone, Default, PartialEq, Eq)]
pub struct DisplayOrder(u32);

impl DisplayOrder {
    pub fn new(value: u32) -> Result<Self, DomainError> {
        if value == 0 {
            return Err(DomainError::DisplayOrderInvalid);
        }
        Ok(Self(value))
    }

    pub fn from_persisted(value: u32) -> Self {
        Self(value)
    }
    pub fn into_inner(&self) -> u32 {
        self.0
    }
}

/// 插入/移动到哪个位置，用意图表达，而不是裸整数
pub enum Position {
    Start,
    Before(Uuid),
    After(Uuid),
}
