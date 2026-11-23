use thiserror::Error;

use crate::user::value_object::{HashedPassword, RawPassword};

pub trait PasswordHasher {
    /// raw 已通过 PasswordSpec 校验
    fn hash(&self, raw: &RawPassword) -> Result<String, PasswordHasherError>;

    /// # Returns
    /// - match: Ok(true)
    /// - not match: Ok(false)
    /// - verify err: Err
    fn verify(&self, raw: &str, hashed: &HashedPassword) -> Result<bool, PasswordHasherError>;
}

#[derive(Debug, Error)]
pub enum PasswordHasherError {
    #[error("密码哈希失败")]
    Hashing(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("密码验证失败")]
    Verification(#[source] Box<dyn std::error::Error + Send + Sync>),
}
