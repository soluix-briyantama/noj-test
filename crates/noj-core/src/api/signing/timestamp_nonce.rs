//! Deterministic timestamp formatting and nonce generation for signing (`#840`).

use crate::api::signing::model::{NonceConfig, NonceFormat, TimestampConfig, TimestampFormat};
use crate::api::vars::format_offset_millis;
use crate::ports::Clock;
use crate::time::format_utc_millis;

const ALPHANUM: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Formats an explicit UTC epoch millisecond timestamp according to `cfg`.
pub fn format_timestamp(utc_millis: i64, cfg: &TimestampConfig) -> String {
    match cfg.format {
        TimestampFormat::UnixSeconds => (utc_millis / 1000).to_string(),
        TimestampFormat::UnixMillis => utc_millis.to_string(),
        TimestampFormat::Iso8601Utc => format_utc_millis(utc_millis),
        TimestampFormat::Iso8601Offset => format_offset_millis(utc_millis, cfg.tz_offset_minutes),
    }
}

/// Formats the current time from `clock` according to `cfg`.
pub fn timestamp_from_clock(clock: &dyn Clock, cfg: &TimestampConfig) -> String {
    format_timestamp(clock.now_utc_millis(), cfg)
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Deterministically generates a signing nonce from `(utc_millis, seed)` according to `cfg`.
pub fn generate_nonce(utc_millis: i64, seed: u64, cfg: &NonceConfig) -> String {
    let mut state = seed ^ (utc_millis as u64).rotate_left(17);
    match &cfg.format {
        NonceFormat::UuidV4 => {
            let hi = splitmix64(&mut state);
            let lo = splitmix64(&mut state);
            let mut bytes = [0u8; 16];
            bytes[..8].copy_from_slice(&hi.to_be_bytes());
            bytes[8..].copy_from_slice(&lo.to_be_bytes());
            bytes[6] = (bytes[6] & 0x0f) | 0x40;
            bytes[8] = (bytes[8] & 0x3f) | 0x80;
            format!(
                "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                bytes[0], bytes[1], bytes[2], bytes[3],
                bytes[4], bytes[5],
                bytes[6], bytes[7],
                bytes[8], bytes[9],
                bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
            )
        }
        NonceFormat::AlphaNumeric { length } => {
            let len = (*length).clamp(1, 128);
            let mut out = String::with_capacity(len);
            for _ in 0..len {
                let idx = (splitmix64(&mut state) as usize) % ALPHANUM.len();
                out.push(char::from(ALPHANUM[idx]));
            }
            out
        }
        NonceFormat::Hex { byte_len } => {
            let nbytes = (*byte_len).clamp(1, 64);
            let mut out = String::with_capacity(nbytes * 2);
            let mut generated = 0usize;
            while generated < nbytes {
                let chunk = splitmix64(&mut state).to_be_bytes();
                for &b in &chunk {
                    if generated >= nbytes {
                        break;
                    }
                    out.push_str(&format!("{b:02x}"));
                    generated += 1;
                }
            }
            out
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    struct FixedClock(i64);
    impl Clock for FixedClock {
        fn now_utc_millis(&self) -> i64 {
            self.0
        }
    }

    #[test]
    fn timestamp_formats_and_clock_trait() {
        // 2026-10-13T03:00:00.000Z == 1791860400000 ms
        let ms = 1_791_860_400_000_i64;
        let clock = FixedClock(ms);
        assert_eq!(
            timestamp_from_clock(
                &clock,
                &TimestampConfig {
                    format: TimestampFormat::UnixSeconds,
                    tz_offset_minutes: 0
                }
            ),
            "1791860400"
        );
        assert_eq!(
            timestamp_from_clock(
                &clock,
                &TimestampConfig {
                    format: TimestampFormat::Iso8601Offset,
                    tz_offset_minutes: 420
                }
            ),
            "2026-10-13T10:00:00+07:00"
        );
    }

    #[test]
    fn nonce_formats_are_deterministic_for_same_seed() {
        let uuid = generate_nonce(1000, 42, &NonceConfig::default());
        assert_eq!(uuid.len(), 36);
        assert_eq!(uuid, generate_nonce(1000, 42, &NonceConfig::default()));
        assert_ne!(uuid, generate_nonce(1000, 43, &NonceConfig::default()));

        let alnum = generate_nonce(
            1000,
            42,
            &NonceConfig {
                format: NonceFormat::AlphaNumeric { length: 24 },
            },
        );
        assert_eq!(alnum.len(), 24);
        assert!(alnum.chars().all(|c| c.is_ascii_alphanumeric()));

        let hex = generate_nonce(
            1000,
            42,
            &NonceConfig {
                format: NonceFormat::Hex { byte_len: 16 },
            },
        );
        assert_eq!(hex.len(), 32);
        assert!(hex.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
