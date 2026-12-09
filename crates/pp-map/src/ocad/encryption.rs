//! The encryption of map files (`Encryptor` of `InputOutput.cs`): AES-256 in CBC mode with PKCS7 padding, with
//! the key of Purple Pen, the crates `aes` and `cbc` (decision D18). An encrypted file is a prefix of 8 bytes,
//! the initialization vector (16 bytes) and the encrypted data.
//!
//! Differences from the C# class: the streams are byte slices; [`encrypt`] takes the initialization vector
//! from the caller, because the approved crates have no random number generator (C# `Aes.GenerateIV`): the
//! caller must give a fresh unpredictable vector for each file. `CreateKey` is not ported (it is not used).

use super::binary::{OcadFileFormatException, OcadResult};
use super::io::{AES_IV_SIZE, ENCRYPTION_PREFIX_OCAD, split_encrypted};
use aes::Aes256;
use aes::cipher::block_padding::Pkcs7;
use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};

/// The encryption key of Purple Pen, in Base64 (`encryptionKey`; must not change).
pub const ENCRYPTION_KEY: &str = "drMTD3mTy0lI3AUwdmBjudvB1miFPLIrEQZ6ztWxnZc=";

/// The direction of a translation (`Encryptor.CryptMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CryptMode {
    /// Encrypt.
    Encrypt,
    /// Decrypt.
    Decrypt,
}

/// The value of a Base64 character, `None` for another character.
fn base64_value(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some(u32::from(c - b'A')),
        b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
        b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

/// Decodes Base64 as `Convert.FromBase64String`: white space is ignored, the length must be a multiple of 4,
/// with at most two `=` of padding at the end. `None` where .NET throws a `FormatException`.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let chars: Vec<u8> = text.bytes().filter(|c| !matches!(c, b' ' | b'\t' | b'\r' | b'\n')).collect();
    if !chars.len().is_multiple_of(4) {
        return None;
    }
    let padding = chars.iter().rev().take_while(|c| **c == b'=').count();
    if padding > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(chars.len() / 4 * 3);
    let blocks = chars.len() / 4;
    for (block_index, block) in chars.chunks(4).enumerate() {
        let pad = if block_index + 1 == blocks { padding } else { 0 };
        let mut value = 0u32;
        for (k, &c) in block.iter().enumerate() {
            let v = if k >= 4 - pad { 0 } else { base64_value(c)? };
            value = (value << 6) | v;
        }
        out.extend_from_slice(&value.to_be_bytes()[1..4 - pad]);
    }
    Some(out)
}

/// The key of Purple Pen as bytes.
fn key() -> OcadResult<Vec<u8>> {
    from_base64(ENCRYPTION_KEY).ok_or_else(|| OcadFileFormatException::new("Invalid encryption key"))
}

/// Decrypts an encrypted file: skips the prefix (of the length of the OCAD prefix), reads the vector and
/// decrypts the rest (`TranslateStream` with `CryptMode.Decrypt`). Returns the prefix and the data.
pub fn decrypt(bytes: &[u8]) -> OcadResult<(Vec<u8>, Vec<u8>)> {
    let layout = split_encrypted(bytes)?;
    let decryptor = cbc::Decryptor::<Aes256>::new_from_slices(&key()?, layout.iv)
        .map_err(|_| OcadFileFormatException::new("Invalid encryption key or vector"))?;
    let mut out = vec![0u8; layout.data.len()];
    let len = decryptor
        .decrypt_padded_b2b::<Pkcs7>(layout.data, &mut out)
        .map_err(|_| OcadFileFormatException::new("Padding is invalid and cannot be removed."))?
        .len();
    out.truncate(len);
    Ok((layout.prefix.to_vec(), out))
}

/// Encrypts data: the prefix, the vector and the encrypted data (`TranslateStream` with
/// `CryptMode.Encrypt`). The vector must be fresh and unpredictable for each file.
pub fn encrypt(data: &[u8], prefix: &[u8], iv: &[u8; AES_IV_SIZE]) -> OcadResult<Vec<u8>> {
    let encryptor = cbc::Encryptor::<Aes256>::new_from_slices(&key()?, iv)
        .map_err(|_| OcadFileFormatException::new("Invalid encryption key or vector"))?;
    let mut buffer = vec![0u8; (data.len() / 16 + 1) * 16];
    let encrypted = encryptor
        .encrypt_padded_b2b::<Pkcs7>(data, &mut buffer)
        .map_err(|_| OcadFileFormatException::new("Encryption failed"))?;
    let mut out = Vec::with_capacity(prefix.len() + AES_IV_SIZE + encrypted.len());
    out.extend_from_slice(prefix);
    out.extend_from_slice(iv);
    out.extend_from_slice(encrypted);
    Ok(out)
}

/// Translates bytes in one direction (`TranslateStream`); decryption returns the data without the prefix, and
/// encryption uses the OCAD prefix when none is given.
pub fn translate(input: &[u8], mode: CryptMode, prefix: Option<&[u8]>, iv: &[u8; AES_IV_SIZE]) -> OcadResult<Vec<u8>> {
    match mode {
        CryptMode::Encrypt => encrypt(input, prefix.unwrap_or(&ENCRYPTION_PREFIX_OCAD), iv),
        CryptMode::Decrypt => decrypt(input).map(|(_, data)| data),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Base64 as .NET decodes it.
    #[test]
    fn base64() {
        assert_eq!(from_base64("TWFu").unwrap(), b"Man");
        assert_eq!(from_base64("TWE=").unwrap(), b"Ma");
        assert_eq!(from_base64("TQ==").unwrap(), b"M");
        assert_eq!(from_base64("").unwrap(), b"");
        assert!(from_base64("TQ=").is_none());
        assert!(from_base64("T===").is_none());
        assert!(from_base64("TQ==TWFu").is_none());
        assert_eq!(from_base64(ENCRYPTION_KEY).unwrap().len(), 32);
    }

    /// Encryption and decryption are inverse, and bad data is an error.
    #[test]
    fn round_trip() {
        let data = b"some map data that is not a multiple of sixteen";
        let encrypted = encrypt(data, &ENCRYPTION_PREFIX_OCAD, &[7u8; 16]).unwrap();
        assert_eq!(&encrypted[..8], &ENCRYPTION_PREFIX_OCAD);
        let (prefix, plain) = decrypt(&encrypted).unwrap();
        assert_eq!(prefix, ENCRYPTION_PREFIX_OCAD);
        assert_eq!(plain, data);
        assert!(decrypt(&encrypted[..30]).is_err());
        assert!(decrypt(&encrypted[..10]).is_err());
    }
}
