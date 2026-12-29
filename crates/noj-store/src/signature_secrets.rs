//! Encrypted RSA private key vaulting and metadata for signature profiles (`#849`).
//! Keys are validated/decrypted via `parse_rsa_private_key_pem`, stored through `SecretStore`
//! under `noj-test/{workspace_id}/sig/{key_name}` (reusing `KeyringSecretStore` chunking for
//! values above `KEYRING_INLINE_LIMIT`), and never returned in `SignatureKeyMeta` or errors.

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use noj_core::api::secrets::SecretRef;
use noj_core::api::signing::{parse_rsa_private_key_pem, KeyFormat};
use noj_core::{Secret, SecretStore, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::error::StoreError;

pub const SIG_SECRET_SCOPE: &str = "sig";

/// Canonical secret entry key for a signature private key or secret.
pub fn signature_secret_key(workspace_id: &WorkspaceId, key_name: &str) -> String {
    format!("noj-test/{workspace_id}/{SIG_SECRET_SCOPE}/{key_name}")
}

/// Non-sensitive metadata returned after importing a signature private key.
/// Never contains private key bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignatureKeyMeta {
    pub secret_ref: SecretRef,
    pub algorithm: String,
    pub sha256_fingerprint_hex: String,
}

fn validate_key_name(key_name: &str) -> Result<(), StoreError> {
    let trimmed = key_name.trim();
    if trimmed.is_empty()
        || trimmed != key_name
        || key_name.contains('/')
        || key_name.contains('\\')
        || key_name.contains("..")
        || key_name.chars().any(char::is_control)
    {
        return Err(StoreError::InvalidArgument(format!(
            "invalid signature key name '{key_name}'"
        )));
    }
    Ok(())
}

fn encode_normalized_pem(der: &[u8], format: KeyFormat) -> String {
    let label = match format {
        KeyFormat::Pkcs1 => "RSA PRIVATE KEY",
        KeyFormat::Pkcs8 => "PRIVATE KEY",
    };
    let b64 = BASE64_STANDARD.encode(der);
    let mut out = String::with_capacity(b64.len() + b64.len() / 64 + 64);
    out.push_str("-----BEGIN ");
    out.push_str(label);
    out.push_str("-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        if let Ok(line) = std::str::from_utf8(chunk) {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str("-----END ");
    out.push_str(label);
    out.push_str("-----\n");
    // Wipe intermediate base64 buffer before dropping.
    let mut b64_bytes = b64.into_bytes();
    b64_bytes.fill(0);
    out
}

/// Validates and (if encrypted) decrypts an RSA PEM private key, stores the normalized PEM in
/// `store` under `signature_secret_key(workspace_id, key_name)`, and returns secret-free metadata.
pub fn import_signature_private_key(
    store: &dyn SecretStore,
    workspace_id: &WorkspaceId,
    key_name: &str,
    pem_text: &str,
    passphrase: Option<&str>,
) -> Result<SignatureKeyMeta, StoreError> {
    validate_key_name(key_name)?;

    let parsed = parse_rsa_private_key_pem(pem_text, passphrase)?;
    let sha256_fingerprint_hex = parsed.sha256_fingerprint_hex();
    let normalized_pem = encode_normalized_pem(parsed.der(), parsed.format());

    let secret = Secret::new(normalized_pem)?;
    store.set(workspace_id, SIG_SECRET_SCOPE, key_name, &secret)?;

    Ok(SignatureKeyMeta {
        secret_ref: SecretRef::scoped(key_name, SIG_SECRET_SCOPE),
        algorithm: "rsa".to_owned(),
        sha256_fingerprint_hex,
    })
}

/// Loads a previously imported signature private key from `store`.
pub fn load_signature_private_key(
    store: &dyn SecretStore,
    workspace_id: &WorkspaceId,
    key_name: &str,
) -> Result<Option<Secret>, StoreError> {
    validate_key_name(key_name)?;
    Ok(store.get(workspace_id, SIG_SECRET_SCOPE, key_name)?)
}

/// Deletes a signature private key from `store`.
pub fn delete_signature_private_key(
    store: &dyn SecretStore,
    workspace_id: &WorkspaceId,
    key_name: &str,
) -> Result<(), StoreError> {
    validate_key_name(key_name)?;
    store.delete(workspace_id, SIG_SECRET_SCOPE, key_name)?;
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use noj_core::api::signing::KeyParseError;
    use noj_core::secret_entry_key;

    use crate::secrets::MemorySecretStore;

    use super::*;

    // Test-only 2048-bit RSA key (PKCS#1 unencrypted).
    const TEST_RSA_PKCS1_PEM: &str = "\
-----BEGIN RSA PRIVATE KEY-----
MIIEpAIBAAKCAQEAw0Hi5fl3ak384+rKJduxUHg/SgiymgGKm49M6zABfzXTNjHr
u2A1U/wnf6hdV1ZgbH3UlPWKdR/oMqRQYx4jx+aQRTNVgjlXPonWZ8L5fp0xxaWP
Ys4yGUMKeThmGzgZBjNnwOR1Z6g5nS7IE9CeUan8eH6wIsLEcmSaHVfPFCwwxsPM
TBkJwCxaAhacMzB7qjtup1a1xiIrNLkxRcSnvFYt/wLTZE44ZzmS0xCkuto0i1IW
1RRDhJ5Zk1O8m/DSIQTHTxEw6tKfoybNaenYzigLtqvckcOmvG8XKJrj2gwSWKhc
NlKXqoXwCpadUYzZcBRwo7LHPwAQK8yETvUhBwIDAQABAoIBABI1EB06xyMKClVk
ckeCdhqCBADO0Sdhkmpmu+5IZ93+smcg05GsQHzINr9a1KK4GBNgeRS6KsLjip7s
9IlcPkuTLovNZCFZtc7L7UrNWGoxP/q6sVADgzzDeXQL9CArTyYQCrzmxiM4LBss
nr/o7wJqyUihI6KHf+hc2i7MnoThCk56I8TauBXSG1f6MTf7wMg13yjj3AKgwcNf
lnZeiyVLgaT9OYC7TLYZMf/9R9TvQrC9NOGuxwragij2Yhg+6R1zmxt2JHXNW4zn
eSj/vIjJpsb0yq0a8U7XGwin5Mej1wFIzNvFtoBsfwRB22lAviKI+Gl0lN6pzQlT
250qQWECgYEA5yeI1mIGjcaXkpiQkH0065kvu1gydS6TW5zELu75AqQAuq3fvPVe
XvvNgnDjEYH8FYtfycjYiDy2jg2EQAXJ65XRuMABAl6lK4wXtbFZh4znWkeMiMJG
rQPDEgKASWsMskMHLzi6IcptbuRcFHYDfJ+1VjS0/fwsvr8cegyptCcCgYEA2D6a
5opvxupYje9T0yMoVSYqgmXhYNWUXbASQW9ZnkYO01gcPu+z5HK1P+aMHZPZmwtt
xnVJwWX82fZR1Wj1divTjta6OcpfJhfIuIozxdlkLbuToYH+InR949Pz4M7qNSJv
cFAIemv34ZlAWa8pPEgDb16lt/pZAqMWQWLM2CECgYEAy4UNf+QS7SUbMyFMt0rm
G0Fmu0ZuNqppZ9HhEYmqiN6pHbQVOCO5kVuWl/CYnEOcFcP+9IT30QvTl8Li3BO8
ssXYPxgeS13Vgz/3aCvcLfKrh9tTKt4SqCaVy/eTyBCOvy0w2CzUBQhbzbUWNZWq
gEGFwX7qlG1BYDiX9AXOLSUCgYAPIcJhI4rS1o8/z2GEQs+Ntc//s/Vje06Yh7uf
TJVu1+Qtsdq4JLnn4IcCY7WmVDRD/za9TnPMzsA02GG9l0yl6kcxlaEObjTeS4fG
MhWRYLb75EZeZORNsO0mRiyorJIDCdfWeiM9vdRouvqfy/wMtdVXs73Q8/nKj3L9
PFatQQKBgQC9F5HlBhZV0bh5OHpHYrB/19QcxXPJQ76BdzX+WUcxnkydeJ6KBXGc
VidP/FSbzeLws685TRKT9v2jREqtbA0PetZit2VBF6ZxHN2iPdxEydcSByxHLRnX
IXuz/kyRd2HoXZGagccnlGvdEz7xnclJqL99ObTPlz8KZdDPCr76EA==
-----END RSA PRIVATE KEY-----";

    // Same test-only RSA key encrypted with PKCS#8 PBES2 (passphrase "test-pass-123").
    const TEST_RSA_PKCS8_ENC_PEM: &str = "\
-----BEGIN ENCRYPTED PRIVATE KEY-----
MIIFNTBfBgkqhkiG9w0BBQ0wUjAxBgkqhkiG9w0BBQwwJAQQtijbOd34esS7Q5yg
xcOceQICCAAwDAYIKoZIhvcNAgkFADAdBglghkgBZQMEASoEEEoD5ix8ICsE8oXU
rSMZFv0EggTQMXOJN7l3fMQ98tD7SzRZ53j148ZPrB2zZqW3EEmtKkGk3j+8Itsr
Ne+fAq5/vTm8Z77JLKxB4cf2DoJnJwgxwG42wdBHr2yVowLkDGd1Wn3m9SsVA29t
dcKjs2SRrfBblww4O7OvpFMebubNGtCkPL7U2t99OEvcmxgMxLbj5EROndwEo3vf
hP8dwNpr8Zy+aaEYfEHLpwcPqPpPghs2hf+7OaZEgqRNzTaBVUkX+RPVf/DbHSHu
EBxELHldzR1LNhDULnwsfA+mz6A4QBlZavgfFFxY6wk6U2TQx1EY26SdSNwz/ET+
7DmQJqM8DjTqv5WVi6/bkYl72WmPdfz8VteNnfHOOjWag4SaE06QV73PNpAv39fv
2hoLWvcN+I4RFxyTkkoE0xZ+TI0l2lDP+VJzAVrsgbUnpog0lBWIGp0u/O0AKVTp
EWoL8gq+FXS0mOein7RLUfsOBY3nvSdPYM2wfsWa2MNEsVYXKrV/C2cuhpFcglQZ
m34RWYHh3yLfywnq2W4uLPk4EU163FTNlYv4H1+TUv8CSKuIzGLqOV4tDrMSFBOU
VEcz0cbv1HmgF13al0zRDDtXy8EhwlJsVBNFkUhTUFEicqs8O+MMKbPQjO7dCKVm
XPYS/nlPmoedrIh+ic4niiKnW5L5eLAvg1abb2cJF5jOhvGpfsWW/p5nbCYBAVP0
Bh0tyfmUm+nk5hXSuOPAuvgjEEEDS9g00XsOJuw66Lt8qnW2HP3DIb1gJA3vFgwN
w4jcMgrggJ+6gnNPa+REPMx+wi9n/Q4udO6j6bqo2Ai8hYSVZjEWcD6OnDmG5Tyi
seEL1j+P+ENydI1lU6yJYk/v0fIEHn3fMU/w/IBn6/D+fOuHC0bng/K3ILQbMay/
ERQjK20nBVrBxql4Ci4X+NQseyZRgO4umrX+ezdZ44N2EH5+x+97A0ByIwPD3eF/
59Trp15e8J8Pgbe2VWwJ4o0AB654dtcApaHSq+WvQGblgWl4/9CG7EjNtopdmvwy
bBSJrMwqnOeKPcgymQHcQZiH4/z4Uy7Hjf7uKEgzvUAaDzvMab/3N6t9X+ZY8GpK
L3uLj3HhgC8exE7WlXyIbGQ7ovjxD4gG9uPmLk4dMP7VPDxFVtoPIpcgqxdibZ3z
60yOXICo82P+N3x/+7PSX4DaqL+R2QSBqNTPtV5OodPtSokqko9eJfjkf9uQySkU
teo0qDHyE1qrH7AM2FeJYUtfOZr32QsLUKdqa3wtq5XjI/6o8otMl4sOInevVExl
X5jePfmu4hRvWxdA6kLklruRdvd8NC3dfHAmQgVyQFhs7fF2AICzhussViYhOut0
YT5XckB/EEDVFBjiXAhfNIrhc1DUTPS9kiFoSAb/gD4gYYR/aBmMWmjBUSL4zyvP
4WQGlEc2FXFuIVTQMdYoB3LUzADukdL+GhJovfqgcHNklw+Hwd10N8dGqNlfaGEm
TbWgvp6lS0QPC4uTlc+V3eJDNiT+MRbO2/0VAAdmP6FoFOL7aJUAQ1r7G4har39X
7O5yAGqK/j7fo/SogOiF2vqlLSsWbAg7+RwgvFbTQiP5GjeWmxy+PlsGBp3laPHJ
J2efy6TPK4NIcHlfA35EWDclMTLxhSQB4Hv/fHkKnEjVZuN2KNudR2k=
-----END ENCRYPTED PRIVATE KEY-----";

    fn ws() -> WorkspaceId {
        WorkspaceId::parse("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap()
    }

    #[test]
    fn signature_secret_key_matches_canonical_entry_key() {
        let w = ws();
        assert_eq!(
            signature_secret_key(&w, "bi-snap-key"),
            secret_entry_key(&w, SIG_SECRET_SCOPE, "bi-snap-key")
        );
    }

    #[test]
    fn signature_key_import_unencrypted_and_delete_roundtrip() {
        let store = MemorySecretStore::new();
        let w = ws();

        let meta =
            import_signature_private_key(&store, &w, "snap-rsa", TEST_RSA_PKCS1_PEM, None).unwrap();
        assert_eq!(meta.secret_ref, SecretRef::scoped("snap-rsa", "sig"));
        assert_eq!(meta.algorithm, "rsa");
        assert_eq!(meta.sha256_fingerprint_hex.len(), 64);

        // Zero private key bytes in serialized metadata or Debug
        let meta_json = serde_json::to_string(&meta).unwrap();
        let meta_dbg = format!("{meta:?}");
        assert!(!meta_json.contains("MIIEpAIBAAKCAQE"));
        assert!(!meta_dbg.contains("MIIEpAIBAAKCAQE"));
        assert!(!meta_json.contains("PRIVATE KEY"));

        // Stored value re-parses cleanly without passphrase
        let stored = load_signature_private_key(&store, &w, "snap-rsa")
            .unwrap()
            .unwrap();
        let reparsed = parse_rsa_private_key_pem(stored.expose(), None).unwrap();
        assert_eq!(
            reparsed.sha256_fingerprint_hex(),
            meta.sha256_fingerprint_hex
        );

        delete_signature_private_key(&store, &w, "snap-rsa").unwrap();
        assert!(load_signature_private_key(&store, &w, "snap-rsa")
            .unwrap()
            .is_none());
    }

    #[test]
    fn signature_key_import_encrypted_pem_and_wrong_passphrase_never_leak_key() {
        let store = MemorySecretStore::new();
        let w = ws();

        // Wrong passphrase -> KeyParseError::WrongPassphrase with zero key leakage
        let err = import_signature_private_key(
            &store,
            &w,
            "enc-key",
            TEST_RSA_PKCS8_ENC_PEM,
            Some("wrong-pass"),
        )
        .unwrap_err();
        assert!(matches!(
            err,
            StoreError::SignatureKeyError(KeyParseError::WrongPassphrase)
        ));
        assert!(!err.to_string().contains("MIIFNTBfBgkqhkiG9w0"));
        assert!(!format!("{err:?}").contains("MIIFNTBfBgkqhkiG9w0"));
        assert!(!err.to_string().contains("wrong-pass"));

        // Correct passphrase decrypts and stores normalized unencrypted PKCS#8 PEM
        let meta = import_signature_private_key(
            &store,
            &w,
            "enc-key",
            TEST_RSA_PKCS8_ENC_PEM,
            Some("test-pass-123"),
        )
        .unwrap();
        assert_eq!(meta.algorithm, "rsa");
        assert_eq!(meta.sha256_fingerprint_hex.len(), 64);

        let stored = load_signature_private_key(&store, &w, "enc-key")
            .unwrap()
            .unwrap();
        assert!(stored.expose().starts_with("-----BEGIN PRIVATE KEY-----\n"));
        let reparsed = parse_rsa_private_key_pem(stored.expose(), None).unwrap();
        assert_eq!(
            reparsed.sha256_fingerprint_hex(),
            meta.sha256_fingerprint_hex
        );
    }

    #[test]
    fn signature_key_rejects_invalid_key_names() {
        let store = MemorySecretStore::new();
        let w = ws();

        for bad in ["", "  ", "a/b", "a\\b", "../escape", " leading"] {
            assert!(matches!(
                import_signature_private_key(&store, &w, bad, TEST_RSA_PKCS1_PEM, None),
                Err(StoreError::InvalidArgument(_))
            ));
            assert!(matches!(
                delete_signature_private_key(&store, &w, bad),
                Err(StoreError::InvalidArgument(_))
            ));
        }
    }
}
