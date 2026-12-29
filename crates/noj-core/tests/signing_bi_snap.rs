//! Golden tests for OP-7 Bank Indonesia SNAP v1.0/v1.1 templates and PEM key parsing (`#848`, `#865`).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use noj_core::api::signing::{
    apply_placements, compute_hash, compute_hmac, encode_signature, extract_rsa_public_key_der,
    find_signature_template, format_timestamp, parse_rsa_private_key_pem, verify_rsa_pkcs1_v15,
    CustomSignatureBuilder, HashAlgo, KeyFormat, KeyParseError, PlacementTarget, RsaHashAlgo,
    SignatureEncoding, SigningRequestContext, SigningSecretInput,
};

// Test-only 2048-bit RSA key generated specifically for unit testing (PKCS#1 unencrypted).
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

// Same test-only RSA key in unencrypted PKCS#8 format.
const TEST_RSA_PKCS8_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQDDQeLl+XdqTfzj
6sol27FQeD9KCLKaAYqbj0zrMAF/NdM2Meu7YDVT/Cd/qF1XVmBsfdSU9Yp1H+gy
pFBjHiPH5pBFM1WCOVc+idZnwvl+nTHFpY9izjIZQwp5OGYbOBkGM2fA5HVnqDmd
LsgT0J5Rqfx4frAiwsRyZJodV88ULDDGw8xMGQnALFoCFpwzMHuqO26nVrXGIis0
uTFFxKe8Vi3/AtNkTjhnOZLTEKS62jSLUhbVFEOEnlmTU7yb8NIhBMdPETDq0p+j
Js1p6djOKAu2q9yRw6a8bxcomuPaDBJYqFw2UpeqhfAKlp1RjNlwFHCjssc/ABAr
zIRO9SEHAgMBAAECggEAEjUQHTrHIwoKVWRyR4J2GoIEAM7RJ2GSama77khn3f6y
ZyDTkaxAfMg2v1rUorgYE2B5FLoqwuOKnuz0iVw+S5Mui81kIVm1zsvtSs1YajE/
+rqxUAODPMN5dAv0ICtPJhAKvObGIzgsGyyev+jvAmrJSKEjood/6FzaLsyehOEK
TnojxNq4FdIbV/oxN/vAyDXfKOPcAqDBw1+Wdl6LJUuBpP05gLtMthkx//1H1O9C
sL004a7HCtqCKPZiGD7pHXObG3Ykdc1bjOd5KP+8iMmmxvTKrRrxTtcbCKfkx6PX
AUjM28W2gGx/BEHbaUC+Ioj4aXSU3qnNCVPbnSpBYQKBgQDnJ4jWYgaNxpeSmJCQ
fTTrmS+7WDJ1LpNbnMQu7vkCpAC6rd+89V5e+82CcOMRgfwVi1/JyNiIPLaODYRA
BcnrldG4wAECXqUrjBe1sVmHjOdaR4yIwkatA8MSAoBJawyyQwcvOLohym1u5FwU
dgN8n7VWNLT9/Cy+vxx6DKm0JwKBgQDYPprmim/G6liN71PTIyhVJiqCZeFg1ZRd
sBJBb1meRg7TWBw+77PkcrU/5owdk9mbC23GdUnBZfzZ9lHVaPV2K9OO1ro5yl8m
F8i4ijPF2WQtu5Ohgf4idH3j0/Pgzuo1Im9wUAh6a/fhmUBZryk8SANvXqW3+lkC
oxZBYszYIQKBgQDLhQ1/5BLtJRszIUy3SuYbQWa7Rm42qmln0eERiaqI3qkdtBU4
I7mRW5aX8JicQ5wVw/70hPfRC9OXwuLcE7yyxdg/GB5LXdWDP/doK9wt8quH21Mq
3hKoJpXL95PIEI6/LTDYLNQFCFvNtRY1laqAQYXBfuqUbUFgOJf0Bc4tJQKBgA8h
wmEjitLWjz/PYYRCz421z/+z9WN7TpiHu59MlW7X5C2x2rgkuefghwJjtaZUNEP/
Nr1Oc8zOwDTYYb2XTKXqRzGVoQ5uNN5Lh8YyFZFgtvvkRl5k5E2w7SZGLKiskgMJ
19Z6Iz291Gi6+p/L/Ay11VezvdDz+cqPcv08Vq1BAoGBAL0XkeUGFlXRuHk4ekdi
sH/X1BzFc8lDvoF3Nf5ZRzGeTJ14nooFcZxWJ0/8VJvN4vCzrzlNEpP2/aNESq1s
DQ961mK3ZUEXpnEc3aI93ETJ1xIHLEctGdche7P+TJF3YehdkZqBxyeUa90TPvGd
yUmov305tM+XPwpl0M8KvvoQ
-----END PRIVATE KEY-----";

// Same test-only RSA key encrypted with PKCS#8 PBES2 (PBKDF2-HMAC-SHA256 + AES-256-CBC), passphrase "test-pass-123".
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

// Same test-only RSA key encrypted with traditional OpenSSL PEM AES-256-CBC, passphrase "trad-pass-456".
const TEST_RSA_PKCS1_ENC_PEM: &str = "\
-----BEGIN RSA PRIVATE KEY-----
Proc-Type: 4,ENCRYPTED
DEK-Info: AES-256-CBC,20F46316D2AC25AD892D9723243A0575

EEmHiqpWSbGUzBC+gtQWsmMlBSEQamjXWILtD+IV1+WrvRQWHpgvezGO+VLsSoHp
W8g6G3KYyDZCVLRPNSIYwIAcHShnDxeTycd6tCi3ymxWQUMYAxWrtR0mXAOZeeBp
EJc3jIFEEuigW5zDpxJ0FX5nDihNQGcI36yECFSezTe8WwcjoZ9vZPN8J5oTCf1r
ZM/aQ0evatmYc1iXbKIKHrAxOxoC1lXkdggU5rOtYkHzXa1FFBdZaVOpUGbaWsRW
okbUuhtsXPmyfBoC+L0YUc/bBCeSr7ZHlfxb5d6+4I+VXq2vezriJBHXusVyA6DG
ygs1tRRJ2Ii904sjpj8m7QjKli0+e1QlFEcXbCBp7DL5147ESFS4HRQ7cDiNNGK/
y6tdS0fdB8bVBH0R6sHmULzNdEk9g2K+P4TRR5QL5jhEnUlI1gCNIKi6NzAcbYF9
nIePHIri+ljb4kO+3c8cyoxj7I48ePM9Cc+3RtgCOkP0nR9WaaAjw1qLeaKn/PFZ
90zuC7SMTK4ov0W5cEij80lt3LufST+Fg4oef9++5JOgB9kQEFFmGNjIFNN+V3Xw
wHti4MPZajY/PoI5GSyPeqke7mXibnRc/PlfrYBBKZo+ky80nTGEs1jKTLstaumK
PsKBQZuQS/owBcg0j7omxFLxrBynFJQiKbuoWIYwp4ChYVumFoMsbp2D82FuDnhX
1hkMs5HdZSj2fQMsB/J3DJQ0GKZULrcJdw+uZ1C36zd5GNTWnMcQMvztgt5FYRCU
GE1xarZQx99wuIC47Xyy5KXU0HQjZO1z8PDydMIwrv0/FlTYkMwOejdalf3tkuRS
QZAF9nd//kETvsCWihnOlesi4IpzmeqUyyeMzDytPz3CU8+46Nsk7VmIWDCr1Ys/
Fatqu7nc8L8WMMzbNGzG2kbf6ruotKuhda6BQU4qh3chJfXuSqlrqFKXXadA79cw
VZw1j08uTMaywzmmwihkXlvbmZN2ydOaTP68iNCfFWaBIJEsPGHnOBxcgfqDaji9
1NLuEV3U4b8ns58FY3EedUjMlnmnXJTvK5T9SaScyLtGo0QAk567EiRrUhVF0ELA
IMWAxeTYQocXviqGyHk86uh5iduFtYi/KtJdVrYlAsVI2/ZPArI2sx0WrbLsglE+
IaOlZiabpSOD1PbBY75Gf0vkIRZLT3UASmOah58lnp+ckt0wfo7+Erdm6PJdPBEQ
rCQ2hZYsViHOnJkgs+JO9IPamN+Jx3rWcnQs/ohdinUYpdkAgwuYDg54rCj5jGY8
+OmTS/R6twCdorxETJNHI6ODmvmPOaPWzqWW2ry0SR7O6FFzbKxmYDTPchH+7tiK
ArVZooU0852zbCdkUm8EGiMSc6qxzar7ugfIJMwBCGqJtkqm+kMPJLkZFof2q6gf
5oQQcpAokhPhV94XMriXx0AKNC6MlqpBtZi9CUENTxOoAf5qXIvuF8UtHrfzrAGY
t7xnJLLT+9ex3bHDKaCytJve6WBU5j1RiXG+zMftq/wxA+CdPBHjIR8+d10Nsx08
jjexnNqJpGGA8BO9ihLmTyW+9dCfEQ/LYBp2j80N4r3+0NVC3scHvXLnPs68M9C5
-----END RSA PRIVATE KEY-----";

#[test]
fn bi_snap_symmetric_transactional_hashes_minified_body_without_mutating_sent_body() {
    let tpl = find_signature_template("bi-snap-symmetric-transactional").unwrap();
    assert!(tpl.description.contains("OP-7"));

    // Unminified JSON body with pretty whitespace and raw number formatting.
    let sent_body = "{\n  \"partnerServiceId\": \"  088899\",\n  \"customerNo\": \"1234567890\",\n  \"amount\": {\n    \"value\": \"10000.00\",\n    \"currency\": \"IDR\"\n  }\n}";
    let expected_minified = r#"{"partnerServiceId":"  088899","customerNo":"1234567890","amount":{"value":"10000.00","currency":"IDR"}}"#;

    let access_token = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.payload.sig";
    let client_secret = b"bi-snap-client-secret-2026";
    // 2026-10-13T03:00:00Z == 2026-10-13T10:00:00+07:00
    let ts = format_timestamp(1_791_860_400_000, &tpl.spec.timestamp);
    assert_eq!(ts, "2026-10-13T10:00:00+07:00");

    let mut vars = BTreeMap::new();
    vars.insert("access_token".to_owned(), access_token.to_owned());
    let empty = BTreeMap::new();

    let ctx = SigningRequestContext {
        method: "POST",
        path: "/v1.0/transfer-va/create-va",
        query: "",
        headers: &[],
        body: sent_body,
        timestamp: &ts,
        nonce: "",
        variables: &vars,
        extracted_fields: &empty,
    };

    let computed = CustomSignatureBuilder::build(
        &tpl.spec,
        &ctx,
        SigningSecretInput::HmacSecret(client_secret),
    )
    .unwrap();

    // Independently compute expected BI SNAP v1.0/v1.1 symmetric signature.
    let body_hash_hex = encode_signature(
        &compute_hash(HashAlgo::Sha256, expected_minified.as_bytes()),
        SignatureEncoding::HexLower,
    );
    let expected_signing_string = format!(
        "POST:/v1.0/transfer-va/create-va:{access_token}:{body_hash_hex}:2026-10-13T10:00:00+07:00"
    );
    assert_eq!(computed.assembled.signing_string, expected_signing_string);

    let expected_mac = compute_hmac(
        HashAlgo::Sha512,
        client_secret,
        expected_signing_string.as_bytes(),
    );
    let expected_b64 = BASE64_STANDARD.encode(&expected_mac);
    assert_eq!(computed.encoded_signature, expected_b64);

    // Apply placement and confirm sent_body is untouched.
    let mut target = PlacementTarget {
        headers: vec![],
        query_params: vec![],
        body: Some(sent_body.to_owned()),
    };
    apply_placements(
        &mut target,
        &tpl.spec.placements,
        &computed.encoded_signature,
    )
    .unwrap();
    assert_eq!(target.body.as_deref(), Some(sent_body));
    assert_eq!(
        target.headers,
        vec![("X-SIGNATURE".to_owned(), expected_b64)]
    );
}

#[test]
fn bi_snap_asymmetric_token_signs_and_verifies_across_all_four_pem_formats() {
    let tpl = find_signature_template("bi-snap-asymmetric-token").unwrap();
    assert!(tpl.description.contains("OP-7"));

    let k_pkcs1 = parse_rsa_private_key_pem(TEST_RSA_PKCS1_PEM, None).unwrap();
    assert_eq!(k_pkcs1.format(), KeyFormat::Pkcs1);

    let k_pkcs8 = parse_rsa_private_key_pem(TEST_RSA_PKCS8_PEM, None).unwrap();
    assert_eq!(k_pkcs8.format(), KeyFormat::Pkcs8);

    let k_pkcs8_enc =
        parse_rsa_private_key_pem(TEST_RSA_PKCS8_ENC_PEM, Some("test-pass-123")).unwrap();
    assert_eq!(k_pkcs8_enc.format(), KeyFormat::Pkcs8);
    assert_eq!(
        k_pkcs8_enc.sha256_fingerprint_hex(),
        k_pkcs8.sha256_fingerprint_hex()
    );

    let k_pkcs1_enc =
        parse_rsa_private_key_pem(TEST_RSA_PKCS1_ENC_PEM, Some("trad-pass-456")).unwrap();
    assert_eq!(k_pkcs1_enc.format(), KeyFormat::Pkcs1);
    assert_eq!(
        k_pkcs1_enc.sha256_fingerprint_hex(),
        k_pkcs1.sha256_fingerprint_hex()
    );

    // Debug output must never leak DER bytes.
    let dbg_str = format!("{k_pkcs8:?}");
    assert!(dbg_str.contains("ParsedRsaKey"));
    assert!(!dbg_str.contains("MIIE"));

    // Wrong passphrase returns WrongPassphrase with zero PEM bytes in Display/Debug.
    let err_p8 = parse_rsa_private_key_pem(TEST_RSA_PKCS8_ENC_PEM, Some("wrong-pass")).unwrap_err();
    assert_eq!(err_p8, KeyParseError::WrongPassphrase);
    assert!(!err_p8.to_string().contains("MIIF"));
    assert!(!format!("{err_p8:?}").contains("MIIF"));

    let err_p1 = parse_rsa_private_key_pem(TEST_RSA_PKCS1_ENC_PEM, Some("wrong-pass")).unwrap_err();
    assert_eq!(err_p1, KeyParseError::WrongPassphrase);
    assert!(!err_p1.to_string().contains("DEK-Info"));
    assert!(!format!("{err_p1:?}").contains("DEK-Info"));

    // Sign with BI SNAP Asymmetric Token template and verify with public key.
    let ts = format_timestamp(1_791_860_400_000, &tpl.spec.timestamp);
    assert_eq!(ts, "2026-10-13T10:00:00+07:00");
    let mut vars = BTreeMap::new();
    vars.insert("client_id".to_owned(), "CLIENT-BI-001".to_owned());
    let empty = BTreeMap::new();
    let ctx = SigningRequestContext {
        method: "POST",
        path: "/v1.0/access-token/b2b",
        query: "",
        headers: &[],
        body: r#"{"grantType":"client_credentials"}"#,
        timestamp: &ts,
        nonce: "",
        variables: &vars,
        extracted_fields: &empty,
    };

    let pub_der = extract_rsa_public_key_der(&k_pkcs8).unwrap();
    for key in [&k_pkcs1, &k_pkcs8, &k_pkcs8_enc, &k_pkcs1_enc] {
        let computed =
            CustomSignatureBuilder::build(&tpl.spec, &ctx, SigningSecretInput::RsaPrivateKey(key))
                .unwrap();
        assert_eq!(
            computed.assembled.signing_string,
            "CLIENT-BI-001|2026-10-13T10:00:00+07:00"
        );
        let sig_bytes = BASE64_STANDARD
            .decode(computed.encoded_signature.as_bytes())
            .unwrap();
        assert!(verify_rsa_pkcs1_v15(
            RsaHashAlgo::Sha256,
            &pub_der,
            computed.assembled.signing_string.as_bytes(),
            &sig_bytes
        ));
    }
}
