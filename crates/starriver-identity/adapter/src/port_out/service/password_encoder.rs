use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use starriver_identity_domain::user::{
    self,
    port::PasswordHasherError,
    value_object::{HashedPassword, RawPassword},
};

#[derive(Clone, Default)]
pub struct Argon2PasswordEncoder {
    argon2: Argon2<'static>,
}

impl user::port::PasswordHasher for Argon2PasswordEncoder {
    fn hash(&self, password: &RawPassword) -> Result<String, PasswordHasherError> {
        self.argon2
            .hash_password(password.as_str().as_bytes())
            .map(|e| e.to_string())
            .map_err(|e| PasswordHasherError::Hashing(e.to_string()))
    }

    fn verify(&self, raw: &str, hashed: &HashedPassword) -> Result<bool, PasswordHasherError> {
        let password_hash = PasswordHash::new(hashed.as_str())
            .map_err(|e| PasswordHasherError::Verification(e.to_string()))?;
        match self.argon2.verify_password(raw.as_bytes(), &password_hash) {
            Ok(()) => Ok(true),
            Err(argon2::password_hash::Error::PasswordInvalid) => Ok(false), // 密码不匹配
            Err(e) => Err(PasswordHasherError::Verification(e.to_string())),
        }
    }
}
