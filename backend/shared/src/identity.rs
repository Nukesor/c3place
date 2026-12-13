//! Cryptographic identity handling.
//!
//! This module takes care of both, creating signed identities, as well as verifying signed
//! identities.

use std::{fs::read_to_string, path::Path, time::SystemTime};

use ed25519_dalek::{
    Signature,
    Signer,
    SigningKey,
    Verifier,
    VerifyingKey,
    pkcs8::{DecodePrivateKey, DecodePublicKey},
};
use uuid::Uuid;

use crate::eyre_prelude::*;

/// Create a new, signed identity in the form of a UUID.
pub fn create_identity(signer: &SigningKey) -> Result<(Uuid, Signature)> {
    let time = SystemTime::now();
    let uuid = Uuid::new_v7(
        time.try_into()
            .wrap_err("Failed to get system time for uuid creation.")?,
    );

    let signature = create_signature(signer, uuid.as_bytes());

    Ok((uuid, signature))
}

/// Reads a PEM encoded public key and returns an initialized [`VerifyingKey`].
pub fn read_verifying_key(path: &Path) -> Result<VerifyingKey> {
    let public_pem = read_to_string(path).wrap_err("Failed to read public signing key")?;

    Ok(VerifyingKey::from_public_key_pem(&public_pem)?)
}

/// Reads a PKCS8 PEM encoded private key and returns an initialized [`SigningKey`].
pub fn read_signing_key(path: &Path) -> Result<SigningKey> {
    let public_pem = read_to_string(path).wrap_err("Failed to read private signing key")?;

    Ok(SigningKey::from_pkcs8_pem(&public_pem)?)
}

/// Verify the identity of a given bytestream and its respective signature, given a
/// [`VerifyingKey`].
///
/// Returns `false` if the identity is not valid or the cryptography is not sound.
pub fn verify_identity(verifyer: VerifyingKey, message: &[u8], signature: &Signature) -> bool {
    verifyer.verify(message, signature).is_ok()
}

/// Create a signature for a given bytestream.
pub fn create_signature(signer: &SigningKey, message: &[u8]) -> Signature {
    signer.sign(message)
}
