//! Pure safe FIPS 197 AES-128/256-CBC + PKCS#7 decryption (`#![forbid(unsafe_code)]`)
//! used solely for decrypting passphrase-protected PEM/PKCS#8 private keys.

use zeroize::Zeroizing;

#[rustfmt::skip]
const SBOX: [u8; 256] = [
    0x63,0x7c,0x77,0x7b,0xf2,0x6b,0x6f,0xc5,0x30,0x01,0x67,0x2b,0xfe,0xd7,0xab,0x76,
    0xca,0x82,0xc9,0x7d,0xfa,0x59,0x47,0xf0,0xad,0xd4,0xa2,0xaf,0x9c,0xa4,0x72,0xc0,
    0xb7,0xfd,0x93,0x26,0x36,0x3f,0xf7,0xcc,0x34,0xa5,0xe5,0xf1,0x71,0xd8,0x31,0x15,
    0x04,0xc7,0x23,0xc3,0x18,0x96,0x05,0x9a,0x07,0x12,0x80,0xe2,0xeb,0x27,0xb2,0x75,
    0x09,0x83,0x2c,0x1a,0x1b,0x6e,0x5a,0xa0,0x52,0x3b,0xd6,0xb3,0x29,0xe3,0x2f,0x84,
    0x53,0xd1,0x00,0xed,0x20,0xfc,0xb1,0x5b,0x6a,0xcb,0xbe,0x39,0x4a,0x4c,0x58,0xcf,
    0xd0,0xef,0xaa,0xfb,0x43,0x4d,0x33,0x85,0x45,0xf9,0x02,0x7f,0x50,0x3c,0x9f,0xa8,
    0x51,0xa3,0x40,0x8f,0x92,0x9d,0x38,0xf5,0xbc,0xb6,0xda,0x21,0x10,0xff,0xf3,0xd2,
    0xcd,0x0c,0x13,0xec,0x5f,0x97,0x44,0x17,0xc4,0xa7,0x7e,0x3d,0x64,0x5d,0x19,0x73,
    0x60,0x81,0x4f,0xdc,0x22,0x2a,0x90,0x88,0x46,0xee,0xb8,0x14,0xde,0x5e,0x0b,0xdb,
    0xe0,0x32,0x3a,0x0a,0x49,0x06,0x24,0x5c,0xc2,0xd3,0xac,0x62,0x91,0x95,0xe4,0x79,
    0xe7,0xc8,0x37,0x6d,0x8d,0xd5,0x4e,0xa9,0x6c,0x56,0xf4,0xea,0x65,0x7a,0xae,0x08,
    0xba,0x78,0x25,0x2e,0x1c,0xa6,0xb4,0xc6,0xe8,0xdd,0x74,0x1f,0x4b,0xbd,0x8b,0x8a,
    0x70,0x3e,0xb5,0x66,0x48,0x03,0xf6,0x0e,0x61,0x35,0x57,0xb9,0x86,0xc1,0x1d,0x9e,
    0xe1,0xf8,0x98,0x11,0x69,0xd9,0x8e,0x94,0x9b,0x1e,0x87,0xe9,0xce,0x55,0x28,0xdf,
    0x8c,0xa1,0x89,0x0d,0xbf,0xe6,0x42,0x68,0x41,0x99,0x2d,0x0f,0xb0,0x54,0xbb,0x16,
];

#[rustfmt::skip]
const INV_SBOX: [u8; 256] = [
    0x52,0x09,0x6a,0xd5,0x30,0x36,0xa5,0x38,0xbf,0x40,0xa3,0x9e,0x81,0xf3,0xd7,0xfb,
    0x7c,0xe3,0x39,0x82,0x9b,0x2f,0xff,0x87,0x34,0x8e,0x43,0x44,0xc4,0xde,0xe9,0xcb,
    0x54,0x7b,0x94,0x32,0xa6,0xc2,0x23,0x3d,0xee,0x4c,0x95,0x0b,0x42,0xfa,0xc3,0x4e,
    0x08,0x2e,0xa1,0x66,0x28,0xd9,0x24,0xb2,0x76,0x5b,0xa2,0x49,0x6d,0x8b,0xd1,0x25,
    0x72,0xf8,0xf6,0x64,0x86,0x68,0x98,0x16,0xd4,0xa4,0x5c,0xcc,0x5d,0x65,0xb6,0x92,
    0x6c,0x70,0x48,0x50,0xfd,0xed,0xb9,0xda,0x5e,0x15,0x46,0x57,0xa7,0x8d,0x9d,0x84,
    0x90,0xd8,0xab,0x00,0x8c,0xbc,0xd3,0x0a,0xf7,0xe4,0x58,0x05,0xb8,0xb3,0x45,0x06,
    0xd0,0x2c,0x1e,0x8f,0xca,0x3f,0x0f,0x02,0xc1,0xaf,0xbd,0x03,0x01,0x13,0x8a,0x6b,
    0x3a,0x91,0x11,0x41,0x4f,0x67,0xdc,0xea,0x97,0xf2,0xcf,0xce,0xf0,0xb4,0xe6,0x73,
    0x96,0xac,0x74,0x22,0xe7,0xad,0x35,0x85,0xe2,0xf9,0x37,0xe8,0x1c,0x75,0xdf,0x6e,
    0x47,0xf1,0x1a,0x71,0x1d,0x29,0xc5,0x89,0x6f,0xb7,0x62,0x0e,0xaa,0x18,0xbe,0x1b,
    0xfc,0x56,0x3e,0x4b,0xc6,0xd2,0x79,0x20,0x9a,0xdb,0xc0,0xfe,0x78,0xcd,0x5a,0xf4,
    0x1f,0xdd,0xa8,0x33,0x88,0x07,0xc7,0x31,0xb1,0x12,0x10,0x59,0x27,0x80,0xec,0x5f,
    0x60,0x51,0x7f,0xa9,0x19,0xb5,0x4a,0x0d,0x2d,0xe5,0x7a,0x9f,0x93,0xc9,0x9c,0xef,
    0xa0,0xe0,0x3b,0x4d,0xae,0x2a,0xf5,0xb0,0xc8,0xeb,0xbb,0x3c,0x83,0x53,0x99,0x61,
    0x17,0x2b,0x04,0x7e,0xba,0x77,0xd6,0x26,0xe1,0x69,0x14,0x63,0x55,0x21,0x0c,0x7d,
];

const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

/// Error returned by `aes_cbc_decrypt_pkcs7`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AesCbcError {
    InvalidKeyLength,
    InvalidCiphertextLength,
    InvalidPadding,
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            p ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1b;
        }
        b >>= 1;
    }
    p
}

fn expand_key(key: &[u8]) -> Result<(usize, Vec<u8>), AesCbcError> {
    let (nk, nr) = match key.len() {
        16 => (4usize, 10usize),
        32 => (8usize, 14usize),
        _ => return Err(AesCbcError::InvalidKeyLength),
    };
    let total_words = 4 * (nr + 1);
    let mut w = vec![0u8; total_words * 4];
    w[..key.len()].copy_from_slice(key);

    for i in nk..total_words {
        let mut temp = [
            w[(i - 1) * 4],
            w[(i - 1) * 4 + 1],
            w[(i - 1) * 4 + 2],
            w[(i - 1) * 4 + 3],
        ];
        if i % nk == 0 {
            temp = [
                SBOX[usize::from(temp[1])] ^ RCON[i / nk - 1],
                SBOX[usize::from(temp[2])],
                SBOX[usize::from(temp[3])],
                SBOX[usize::from(temp[0])],
            ];
        } else if nk > 6 && i % nk == 4 {
            for b in &mut temp {
                *b = SBOX[usize::from(*b)];
            }
        }
        for j in 0..4 {
            w[i * 4 + j] = w[(i - nk) * 4 + j] ^ temp[j];
        }
    }
    Ok((nr, w))
}

fn add_round_key(state: &mut [u8; 16], rk: &[u8]) {
    for (s, &k) in state.iter_mut().zip(rk.iter()) {
        *s ^= k;
    }
}

fn inv_shift_rows(s: &mut [u8; 16]) {
    // Row 1: shift right by 1
    let t = s[13];
    s[13] = s[9];
    s[9] = s[5];
    s[5] = s[1];
    s[1] = t;
    // Row 2: shift right by 2
    s.swap(2, 10);
    s.swap(6, 14);
    // Row 3: shift right by 3 (= left by 1)
    let t = s[3];
    s[3] = s[7];
    s[7] = s[11];
    s[11] = s[15];
    s[15] = t;
}

fn inv_sub_bytes(s: &mut [u8; 16]) {
    for b in s.iter_mut() {
        *b = INV_SBOX[usize::from(*b)];
    }
}

fn inv_mix_columns(s: &mut [u8; 16]) {
    for c in 0..4 {
        let i = c * 4;
        let (s0, s1, s2, s3) = (s[i], s[i + 1], s[i + 2], s[i + 3]);
        s[i] = gf_mul(s0, 0x0e) ^ gf_mul(s1, 0x0b) ^ gf_mul(s2, 0x0d) ^ gf_mul(s3, 0x09);
        s[i + 1] = gf_mul(s0, 0x09) ^ gf_mul(s1, 0x0e) ^ gf_mul(s2, 0x0b) ^ gf_mul(s3, 0x0d);
        s[i + 2] = gf_mul(s0, 0x0d) ^ gf_mul(s1, 0x09) ^ gf_mul(s2, 0x0e) ^ gf_mul(s3, 0x0b);
        s[i + 3] = gf_mul(s0, 0x0b) ^ gf_mul(s1, 0x0d) ^ gf_mul(s2, 0x09) ^ gf_mul(s3, 0x0e);
    }
}

fn decrypt_block(nr: usize, rk: &[u8], block: &[u8]) -> [u8; 16] {
    let mut s = [0u8; 16];
    s.copy_from_slice(block);

    add_round_key(&mut s, &rk[nr * 16..(nr + 1) * 16]);
    for round in (1..nr).rev() {
        inv_shift_rows(&mut s);
        inv_sub_bytes(&mut s);
        add_round_key(&mut s, &rk[round * 16..(round + 1) * 16]);
        inv_mix_columns(&mut s);
    }
    inv_shift_rows(&mut s);
    inv_sub_bytes(&mut s);
    add_round_key(&mut s, &rk[0..16]);
    s
}

/// Decrypts `ciphertext` with AES-128-CBC (`key.len() == 16`) or AES-256-CBC (`key.len() == 32`)
/// and validates/strips PKCS#7 padding.
pub fn aes_cbc_decrypt_pkcs7(
    key: &[u8],
    iv: &[u8; 16],
    ciphertext: &[u8],
) -> Result<Zeroizing<Vec<u8>>, AesCbcError> {
    if ciphertext.is_empty() || !ciphertext.len().is_multiple_of(16) {
        return Err(AesCbcError::InvalidCiphertextLength);
    }
    let (nr, rk_raw) = expand_key(key)?;
    let rk = Zeroizing::new(rk_raw);

    let mut plain = Zeroizing::new(Vec::with_capacity(ciphertext.len()));
    let mut prev = *iv;
    for chunk in ciphertext.as_chunks::<16>().0 {
        let mut block = decrypt_block(nr, &rk, chunk);
        for (b, &p) in block.iter_mut().zip(prev.iter()) {
            *b ^= p;
        }
        plain.extend_from_slice(&block);
        prev = *chunk;
    }

    let pad = *plain.last().ok_or(AesCbcError::InvalidPadding)?;
    let pad_len = usize::from(pad);
    if pad_len == 0 || pad_len > 16 || pad_len > plain.len() {
        return Err(AesCbcError::InvalidPadding);
    }
    let mut diff = 0u8;
    for &b in &plain[plain.len() - pad_len..] {
        diff |= b ^ pad;
    }
    if diff != 0 {
        return Err(AesCbcError::InvalidPadding);
    }
    let new_len = plain.len() - pad_len;
    plain.truncate(new_len);
    Ok(plain)
}

#[cfg(test)]
pub(crate) fn aes_cbc_encrypt_pkcs7(
    key: &[u8],
    iv: &[u8; 16],
    plaintext: &[u8],
) -> Result<Vec<u8>, AesCbcError> {
    let (nr, rk) = expand_key(key)?;
    let pad_len = 16 - (plaintext.len() % 16);
    let mut padded = Vec::with_capacity(plaintext.len() + pad_len);
    padded.extend_from_slice(plaintext);
    padded.resize(plaintext.len() + pad_len, pad_len as u8);

    let mut out = Vec::with_capacity(padded.len());
    let mut prev = *iv;
    for chunk in padded.as_chunks::<16>().0 {
        let mut s = [0u8; 16];
        for i in 0..16 {
            s[i] = chunk[i] ^ prev[i];
        }
        add_round_key(&mut s, &rk[0..16]);
        for round in 1..nr {
            for b in &mut s {
                *b = SBOX[usize::from(*b)];
            }
            // ShiftRows
            let t = s[1];
            s[1] = s[5];
            s[5] = s[9];
            s[9] = s[13];
            s[13] = t;
            s.swap(2, 10);
            s.swap(6, 14);
            let t = s[15];
            s[15] = s[11];
            s[11] = s[7];
            s[7] = s[3];
            s[3] = t;
            // MixColumns
            for c in 0..4 {
                let i = c * 4;
                let (s0, s1, s2, s3) = (s[i], s[i + 1], s[i + 2], s[i + 3]);
                s[i] = gf_mul(s0, 2) ^ gf_mul(s1, 3) ^ s2 ^ s3;
                s[i + 1] = s0 ^ gf_mul(s1, 2) ^ gf_mul(s2, 3) ^ s3;
                s[i + 2] = s0 ^ s1 ^ gf_mul(s2, 2) ^ gf_mul(s3, 3);
                s[i + 3] = gf_mul(s0, 3) ^ s1 ^ s2 ^ gf_mul(s3, 2);
            }
            add_round_key(&mut s, &rk[round * 16..(round + 1) * 16]);
        }
        for b in &mut s {
            *b = SBOX[usize::from(*b)];
        }
        let t = s[1];
        s[1] = s[5];
        s[5] = s[9];
        s[9] = s[13];
        s[13] = t;
        s.swap(2, 10);
        s.swap(6, 14);
        let t = s[15];
        s[15] = s[11];
        s[11] = s[7];
        s[7] = s[3];
        s[3] = t;
        add_round_key(&mut s, &rk[nr * 16..(nr + 1) * 16]);

        out.extend_from_slice(&s);
        prev = s;
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn from_hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn fips_197_c1_aes128_block_decrypt() {
        // FIPS 197 Appendix C.1
        let key = from_hex("000102030405060708090a0b0c0d0e0f");
        let pt = from_hex("00112233445566778899aabbccddeeff");
        let ct = from_hex("69c4e0d86a7b0430d8cdb78070b4c55a");
        let (nr, rk) = expand_key(&key).unwrap();
        assert_eq!(decrypt_block(nr, &rk, &ct), pt.as_slice());
    }

    #[test]
    fn fips_197_c3_aes256_block_decrypt() {
        // FIPS 197 Appendix C.3
        let key = from_hex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
        let pt = from_hex("00112233445566778899aabbccddeeff");
        let ct = from_hex("8ea2b7ca516745bfeafc49904b496089");
        let (nr, rk) = expand_key(&key).unwrap();
        assert_eq!(decrypt_block(nr, &rk, &ct), pt.as_slice());
    }

    #[test]
    fn cbc_pkcs7_roundtrip_and_padding_rejection() {
        let key = [0x42u8; 32];
        let iv = [0x11u8; 16];
        let msg = b"hello AES-256-CBC PKCS#7 padding check!";
        let ct = aes_cbc_encrypt_pkcs7(&key, &iv, msg).unwrap();
        let pt = aes_cbc_decrypt_pkcs7(&key, &iv, &ct).unwrap();
        assert_eq!(pt.as_slice(), msg);

        let mut bad_ct = ct.clone();
        let last = bad_ct.len() - 1;
        bad_ct[last] ^= 0xff;
        assert_eq!(
            aes_cbc_decrypt_pkcs7(&key, &iv, &bad_ct),
            Err(AesCbcError::InvalidPadding)
        );
    }
}
