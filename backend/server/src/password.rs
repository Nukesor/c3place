//! Password utilities
use argon2::{
    Argon2,
    password_hash::{Error, PasswordHasher, PasswordVerifier},
};

#[cfg(not(feature = "integration-test"))]
fn argon_configuration() -> Argon2<'static> {
    Argon2::default()
}

/// Use argon with low iteration numbers for faster tests.
#[cfg(feature = "integration-test")]
fn argon_configuration() -> Argon2<'static> {
    Argon2::new(
        argon2::Algorithm::default(),
        argon2::Version::default(),
        argon2::Params::new(8, 1, 1, None).expect("Invalid Argon2 parameters"),
    )
}

/// Cryptographically hash a given cleartext password and return a hash.
///
/// ```
/// use c3place::password::hash_password;
///
/// let hash = hash_password("hunter2").unwrap();
/// // Hashes are salted and should never be identical on re-hash.
/// assert_ne!(hash, hash_password("hunter2").unwrap());
/// ```
pub fn hash_password(password: &str) -> Result<String, Error> {
    let argon2 = argon_configuration();
    let hashed = argon2.hash_password(password.as_bytes())?.to_string();
    Ok(hashed)
}

/// Compare a cleartext password to a hashed password.
/// ```
/// use c3place::password::{hash_password, verify_password};
///
/// let password = "correct horse battery staple";
/// let correct_hash = hash_password(&password).unwrap();
/// let incorrect_hash = hash_password("asdf").unwrap();
/// assert!(verify_password(password, &correct_hash).is_ok());
/// assert!(verify_password("incorrect horse battery staple", &correct_hash).is_err());
/// assert!(verify_password(password, &incorrect_hash).is_err());
/// ```
pub fn verify_password(candidate: &str, hashed: &str) -> Result<(), Error> {
    let argon2 = Argon2::default();
    argon2.verify_password(candidate.as_bytes(), hashed)?;
    Ok(())
}
