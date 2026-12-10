use aes::cipher::{Block, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::Aes256;

use crate::error::{Error, Result};

const KEY: [u8; 32] = [
    0xD7, 0x8C, 0x32, 0x4A, 0x94, 0x42, 0x94, 0x3C, 0x6D, 0x65, 0xCE, 0x98, 0x81, 0x85, 0x4C, 0x41, 0x68, 0x99, 0x22, 0x0C, 0xC7, 0xA1,
    0x46, 0x40, 0x93, 0x9B, 0x96, 0x3C, 0x93, 0x2A, 0x6F, 0xAF,
];
const CRC_SEED: u32 = 0xEFCB_F201;

const fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

static TABLE: [u32; 256] = crc_table();

/// MSB-first CRC32 (poly 0x04C11DB7) over the ciphertext with the game's seed.
pub fn crc32(data: &[u8]) -> u32 {
    let mut r = !CRC_SEED;
    for &b in data {
        r = (r << 8) ^ TABLE[((r >> 24) as u8 ^ b) as usize];
    }
    !r
}

fn ecb(data: &mut [u8], decrypt: bool) {
    let cipher = Aes256::new_from_slice(&KEY).expect("key length");
    for chunk in data.chunks_exact_mut(16) {
        let mut b = Block::<Aes256>::default();
        b.copy_from_slice(chunk);
        if decrypt {
            cipher.decrypt_block(&mut b);
        } else {
            cipher.encrypt_block(&mut b);
        }
        chunk.copy_from_slice(&b);
    }
}

/// Envelope: u32 len | u32 crc | ciphertext.
pub fn decrypt_file(raw: &[u8]) -> Result<Vec<u8>> {
    if raw.len() < 8 {
        return Err(Error::parse("file too short"));
    }
    let len = u32::from_le_bytes(raw[0..4].try_into().unwrap()) as usize;
    let crc = u32::from_le_bytes(raw[4..8].try_into().unwrap());
    if !len.is_multiple_of(16) || raw.len() != 8 + len {
        return Err(Error::parse("unexpected envelope length"));
    }
    let ct = &raw[8..];
    if crc32(ct) != crc {
        return Err(Error::parse("CRC mismatch"));
    }
    let mut plain = ct.to_vec();
    ecb(&mut plain, true);
    Ok(plain)
}

pub fn encrypt_file(plain: &[u8]) -> Vec<u8> {
    assert!(plain.len().is_multiple_of(16), "plaintext must be block aligned");
    let mut ct = plain.to_vec();
    ecb(&mut ct, false);
    let mut out = Vec::with_capacity(ct.len() + 8);
    out.extend_from_slice(&(ct.len() as u32).to_le_bytes());
    out.extend_from_slice(&crc32(&ct).to_le_bytes());
    out.extend_from_slice(&ct);
    out
}
