//! The sealed file: compressed, encrypted, then signed.
//!
//! ```text
//!  0  4  "ASEV"
//!  4  1  layout, 1
//!  5  1  which encryption key
//!  6  1  which signing key
//!  7  1  compression, 1 = raw DEFLATE
//!  8 12  nonce
//! 20  n  AES-256-GCM ciphertext and its 16-byte tag; bytes 0 to 20 are the
//!        additional data
//!  …  64  Ed25519 signature of everything before it
//! ```

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

const MAGIC: &[u8; 4] = b"ASEV";
const LAYOUT: u8 = 1;
const DEFLATE: u8 = 1;
const HEADER: usize = 20;
const TAG: usize = 16;
const SIGNATURE: usize = 64;
/// No event comes near this once unpacked.
pub const MAX_JSON: usize = 16 * 1024 * 1024;

/// What a publishing computer holds. Never part of the program: it is read from
/// a file on that computer.
pub struct Keys {
    pub encryption_id: u8,
    pub encryption: [u8; 32],
    pub signing_id: u8,
    pub signing: [u8; 32],
}

/// What a reader holds: the current keys and the spare ones.
#[derive(Default)]
pub struct Reader {
    pub encryption: Vec<(u8, [u8; 32])>,
    pub signing: Vec<(u8, [u8; 32])>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Not one of our files, or cut short.
    NotSealed,
    /// Made by a newer program.
    Newer,
    UnknownKey,
    /// Changed on the way, or not from us.
    BadSignature,
    BadData,
    Random,
}

pub fn seal(json: &[u8], keys: &Keys) -> Result<Vec<u8>, Error> {
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).map_err(|_| Error::Random)?;
    seal_with(json, keys, nonce)
}

/// A nonce used twice with one key gives the contents away, so this is not
/// public: only the samples have a fixed nonce.
pub(crate) fn seal_with(json: &[u8], keys: &Keys, nonce: [u8; 12]) -> Result<Vec<u8>, Error> {
    let mut file = Vec::with_capacity(json.len() / 4);
    file.extend_from_slice(MAGIC);
    file.extend_from_slice(&[LAYOUT, keys.encryption_id, keys.signing_id, DEFLATE]);
    file.extend_from_slice(&nonce);
    let packed = miniz_oxide::deflate::compress_to_vec(json, 9);
    let sealed = Aes256Gcm::new(&keys.encryption.into())
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: &packed, aad: &file })
        .map_err(|_| Error::BadData)?;
    file.extend_from_slice(&sealed);
    let signature = SigningKey::from_bytes(&keys.signing).sign(&file);
    file.extend_from_slice(&signature.to_bytes());
    Ok(file)
}

pub fn open(file: &[u8], reader: &Reader) -> Result<Vec<u8>, Error> {
    let find = |keys: &[(u8, [u8; 32])], id: u8| keys.iter().find(|k| k.0 == id).map(|k| k.1).ok_or(Error::UnknownKey);
    if file.len() < 5 || &file[..4] != MAGIC {
        return Err(Error::NotSealed);
    }
    if file[4] != LAYOUT {
        return Err(Error::Newer);
    }
    if file.len() < HEADER + TAG + SIGNATURE {
        return Err(Error::NotSealed);
    }
    let (signed, signature) = file.split_at(file.len() - SIGNATURE);
    // The signature first: nothing is unpacked that is not ours.
    let signature = Signature::from_slice(signature).map_err(|_| Error::BadSignature)?;
    VerifyingKey::from_bytes(&find(&reader.signing, file[6])?)
        .and_then(|key| key.verify_strict(signed, &signature))
        .map_err(|_| Error::BadSignature)?;
    if file[7] != DEFLATE {
        return Err(Error::Newer);
    }
    let (header, sealed) = signed.split_at(HEADER);
    let packed = Aes256Gcm::new(&find(&reader.encryption, file[5])?.into())
        .decrypt(Nonce::from_slice(&header[8..]), Payload { msg: sealed, aad: header })
        .map_err(|_| Error::BadData)?;
    miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, MAX_JSON).map_err(|_| Error::BadData)
}

/// The half of a signing key that readers hold.
pub fn public(signing: &[u8; 32]) -> [u8; 32] {
    SigningKey::from_bytes(signing).verifying_key().to_bytes()
}
