// TEA (Tiny Encryption Algorithm) codec for Ulanzi AU05 vendor HID channel.
// Standard 32-round TEA in ECB mode on little-endian 32-bit words.

const DELTA: u32 = 0x9E37_79B9;
const DECRYPT_SUM_INIT: u32 = 0xC6EF_3720; // DELTA.wrapping_mul(32)
const KEY: [u32; 4] = [0xCAA5_BACA, 0xBC2A_8A6D, 0xCA5A_9EBA, 0x9BB8_8BCA];

pub const REPORT_ID: u8 = 0x55;
pub const REPORT_LEN: usize = 64;
pub const PLAINTEXT_LEN: usize = 64;
pub const USABLE_DECRYPT_LEN: usize = 56; // 7 complete 8-byte blocks out of 63 wire bytes

pub fn encrypt_block(v0: u32, v1: u32) -> (u32, u32) {
    let mut v0 = v0;
    let mut v1 = v1;
    let mut sum: u32 = 0;
    for _ in 0..32 {
        sum = sum.wrapping_add(DELTA);
        v0 = v0.wrapping_add(
            ((v1 << 4).wrapping_add(KEY[0]))
                ^ (v1.wrapping_add(sum))
                ^ ((v1 >> 5).wrapping_add(KEY[1])),
        );
        v1 = v1.wrapping_add(
            ((v0 << 4).wrapping_add(KEY[2]))
                ^ (v0.wrapping_add(sum))
                ^ ((v0 >> 5).wrapping_add(KEY[3])),
        );
    }
    (v0, v1)
}

pub fn decrypt_block(v0: u32, v1: u32) -> (u32, u32) {
    let mut v0 = v0;
    let mut v1 = v1;
    let mut sum: u32 = DECRYPT_SUM_INIT;
    for _ in 0..32 {
        v1 = v1.wrapping_sub(
            ((v0 << 4).wrapping_add(KEY[2]))
                ^ (v0.wrapping_add(sum))
                ^ ((v0 >> 5).wrapping_add(KEY[3])),
        );
        v0 = v0.wrapping_sub(
            ((v1 << 4).wrapping_add(KEY[0]))
                ^ (v1.wrapping_add(sum))
                ^ ((v1 >> 5).wrapping_add(KEY[1])),
        );
        sum = sum.wrapping_sub(DELTA);
    }
    (v0, v1)
}

/// Encrypt a 64-byte plaintext message into a 64-byte HID output report `[0x55, ct[0..63]]`.
pub fn encode_report(plaintext: &[u8; PLAINTEXT_LEN]) -> [u8; REPORT_LEN] {
    let mut ct = [0u8; PLAINTEXT_LEN];
    for block in 0..8 {
        let off = block * 8;
        let v0 = u32::from_le_bytes(plaintext[off..off + 4].try_into().unwrap());
        let v1 = u32::from_le_bytes(plaintext[off + 4..off + 8].try_into().unwrap());
        let (e0, e1) = encrypt_block(v0, v1);
        ct[off..off + 4].copy_from_slice(&e0.to_le_bytes());
        ct[off + 4..off + 8].copy_from_slice(&e1.to_le_bytes());
    }
    let mut report = [0u8; REPORT_LEN];
    report[0] = REPORT_ID;
    report[1..REPORT_LEN].copy_from_slice(&ct[..REPORT_LEN - 1]);
    report
}

/// Decrypt a raw HID input report (either 64 bytes prefixed with 0x55, or 63 bytes without prefix).
/// Only the first 7 complete 8-byte blocks (56 bytes) can be decrypted; bytes 56..64 are zeroed.
pub fn decode_report(raw: &[u8]) -> [u8; PLAINTEXT_LEN] {
    let payload = if raw.first() == Some(&REPORT_ID) {
        &raw[1..]
    } else {
        raw
    };
    let mut pt = [0u8; PLAINTEXT_LEN];
    let blocks = (payload.len() / 8).min(7);
    for block in 0..blocks {
        let off = block * 8;
        let v0 = u32::from_le_bytes(payload[off..off + 4].try_into().unwrap());
        let v1 = u32::from_le_bytes(payload[off + 4..off + 8].try_into().unwrap());
        let (d0, d1) = decrypt_block(v0, v1);
        pt[off..off + 4].copy_from_slice(&d0.to_le_bytes());
        pt[off + 4..off + 8].copy_from_slice(&d1.to_le_bytes());
    }
    pt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_test_vectors() {
        let vectors: [([u8; 8], [u8; 8]); 4] = [
            (
                [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
                [0x38, 0x90, 0xc4, 0x99, 0xa3, 0x60, 0xaa, 0xad],
            ),
            (
                [0x01, 0x06, 0x50, 0x01, 0x00, 0x00, 0x00, 0x00],
                [0x57, 0xdf, 0x12, 0xe6, 0x02, 0xd7, 0x9d, 0xfd],
            ),
            (
                [0x01, 0x0b, 0x88, 0x01, 0x00, 0x00, 0x00, 0x00],
                [0x4e, 0x3e, 0x82, 0x16, 0x20, 0xcf, 0xf3, 0xac],
            ),
            (
                [0x01, 0x0b, 0x89, 0x04, 0x01, 0x00, 0x00, 0x00],
                [0x2f, 0xfe, 0x1a, 0xad, 0x13, 0x00, 0x5a, 0x55],
            ),
        ];

        for (pt, expected_ct) in vectors {
            let mut full_pt = [0u8; 64];
            full_pt[..8].copy_from_slice(&pt);
            let encoded = encode_report(&full_pt);
            assert_eq!(encoded[0], REPORT_ID);
            assert_eq!(&encoded[1..9], &expected_ct);

            let decoded = decode_report(&encoded);
            assert_eq!(&decoded[..8], &pt);
        }
    }
}
