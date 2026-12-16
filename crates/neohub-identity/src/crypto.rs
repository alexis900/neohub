//! Authenticated encryption for OIDC tokens and PKCE verifiers.

use aes_gcm::aead::{Aead as _, Payload};
use aes_gcm::{Aes256Gcm, KeyInit as _, Nonce};
use hkdf::Hkdf;
use rand::RngCore as _;
use rand::rngs::OsRng;
use sha2::{Digest as _, Sha256};

const VERSION: u8 = 1;
const NONCE_LEN: usize = 12;
const TAG_LEN: usize = 16;

/// Encrypts and decrypts secrets bound to a row identifier.
#[derive(Clone)]
pub struct Crypto {
    cipher: Aes256Gcm,
}

impl std::fmt::Debug for Crypto {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Crypto(***)")
    }
}

impl Crypto {
    /// Derives an AES-256-GCM key from the master key with HKDF-SHA-256.
    pub fn new(master_key: &[u8]) -> Result<Self, CryptoError> {
        if master_key.is_empty() {
            return Err(CryptoError);
        }
        let hkdf = Hkdf::<Sha256>::new(Some(b"neohub.identity.v1"), master_key);
        let mut key = [0_u8; 32];
        hkdf.expand(b"aes-256-gcm", &mut key)
            .map_err(|_| CryptoError)?;
        let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| CryptoError)?;
        Ok(Self { cipher })
    }

    /// Encrypts `plaintext` with the row identifier as additional data.
    pub fn encrypt(&self, aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let mut nonce = [0_u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce);
        let ciphertext = self
            .cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| CryptoError)?;
        let mut output = Vec::with_capacity(1 + NONCE_LEN + ciphertext.len());
        output.push(VERSION);
        output.extend_from_slice(&nonce);
        output.extend_from_slice(&ciphertext);
        Ok(output)
    }

    /// Decrypts a value produced by [`Crypto::encrypt`].
    pub fn decrypt(&self, aad: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if ciphertext.len() < 1 + NONCE_LEN + TAG_LEN || ciphertext[0] != VERSION {
            return Err(CryptoError);
        }
        let nonce = &ciphertext[1..1 + NONCE_LEN];
        let body = &ciphertext[1 + NONCE_LEN..];
        self.cipher
            .decrypt(Nonce::from_slice(nonce), Payload { msg: body, aad })
            .map_err(|_| CryptoError)
    }
}

/// Encryption, decryption or key derivation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("cryptographic operation failed")]
pub struct CryptoError;

/// SHA-256 digest used for opaque token storage.
#[must_use]
pub fn sha256(value: &[u8]) -> [u8; 32] {
    let digest = Sha256::digest(value);
    let mut output = [0_u8; 32];
    output.copy_from_slice(&digest);
    output
}

/// Generates a 256-bit random value encoded as unpadded base64url.
#[must_use]
pub fn random_token() -> String {
    use base64::Engine as _;
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

/// Compares two byte slices without short-circuiting on the first mismatch.
#[must_use]
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

#[cfg(test)]
mod tests {
    use super::{Crypto, constant_time_eq, random_token, sha256};

    #[test]
    fn round_trips_with_bound_aad() {
        let crypto = Crypto::new(b"0123456789abcdef0123456789abcdef").expect("key");
        let encrypted = crypto.encrypt(b"row-1", b"secret").expect("encrypt");
        assert_ne!(encrypted, b"secret");
        assert_eq!(
            crypto.decrypt(b"row-1", &encrypted).expect("decrypt"),
            b"secret"
        );
        assert!(crypto.decrypt(b"row-2", &encrypted).is_err());
    }

    #[test]
    fn rejects_corruption_and_empty_keys() {
        let crypto = Crypto::new(b"0123456789abcdef0123456789abcdef").expect("key");
        let mut encrypted = crypto.encrypt(b"row", b"secret").expect("encrypt");
        encrypted[5] ^= 1;
        assert!(crypto.decrypt(b"row", &encrypted).is_err());
        assert!(Crypto::new(b"").is_err());
    }

    #[test]
    fn tokens_are_unique_and_hashes_are_stable() {
        assert_ne!(random_token(), random_token());
        assert_eq!(sha256(b"abc"), sha256(b"abc"));
        assert_ne!(sha256(b"abc"), sha256(b"abd"));
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
    }
}
