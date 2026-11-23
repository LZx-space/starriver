use thiserror::Error;

use crate::user::value_object::{HashedPassword, RawPassword};

pub trait PasswordHasher {
    /// raw 已通过 PasswordSpec 校验
    fn hash(&self, raw: &RawPassword) -> Result<String, PasswordHasherError>;

    /// # Returns
    /// - match: Ok(true)
    /// - not match: Ok(false)
    /// - hasher err: Err
    fn verify(&self, raw: &str, hashed: &HashedPassword) -> Result<bool, PasswordHasherError>;
}

#[derive(Debug, Error)]
pub enum PasswordHasherError {
    #[error("密码哈希失败: {0}")]
    Hashing(String),
    #[error("密码验证失败: {0}")]
    Verification(String),
}
