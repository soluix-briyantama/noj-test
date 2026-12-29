//! Structured API error code catalog (`E-<MODULE>-<NNN>`, #754).

use serde::Serialize;

/// Metadata describing a canonical error code, its cause, and user remediation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorCodeDef {
    pub code: &'static str,
    pub module: &'static str,
    pub title: &'static str,
    pub cause: &'static str,
    pub remediation: &'static str,
}

/// Canonical error code definitions for the API testing subsystem.
pub const ERROR_CODES: &[ErrorCodeDef] = &[
    // HTTP transport (E-HTTP-001..008)
    ErrorCodeDef {
        code: "E-HTTP-001",
        module: "HTTP",
        title: "Invalid Request URL",
        cause: "The request URL is missing a valid scheme, host, or contains malformed syntax.",
        remediation: "Verify the URL starts with http:// or https:// and check unresolved variables.",
    },
    ErrorCodeDef {
        code: "E-HTTP-002",
        module: "HTTP",
        title: "DNS Resolution Failed",
        cause: "The target hostname could not be resolved to an IP address.",
        remediation: "Check the hostname spelling, DNS settings, or local network connectivity.",
    },
    ErrorCodeDef {
        code: "E-HTTP-003",
        module: "HTTP",
        title: "Connection Timed Out",
        cause: "The server did not accept the TCP/TLS connection within the connect timeout.",
        remediation: "Verify the server is reachable, check firewall/VPN rules, or increase the connect timeout.",
    },
    ErrorCodeDef {
        code: "E-HTTP-004",
        module: "HTTP",
        title: "Response Read Timed Out",
        cause: "The server did not send response data within the configured read timeout.",
        remediation: "Increase the read timeout in Request Settings or inspect server latency.",
    },
    ErrorCodeDef {
        code: "E-HTTP-005",
        module: "HTTP",
        title: "Connection Refused",
        cause: "The target host actively refused the connection on the requested port.",
        remediation: "Confirm the service is running and listening on the expected host and port.",
    },
    ErrorCodeDef {
        code: "E-HTTP-006",
        module: "HTTP",
        title: "TLS Handshake Failed",
        cause: "TLS verification failed due to an expired certificate, hostname mismatch, untrusted CA, or cipher mismatch.",
        remediation: "Install the server CA certificate, fix the hostname, or disable TLS verification only for local dev.",
    },
    ErrorCodeDef {
        code: "E-HTTP-007",
        module: "HTTP",
        title: "HTTP Protocol Error",
        cause: "The peer sent a malformed HTTP/1.1 or HTTP/2 frame or violated protocol framing.",
        remediation: "Retry with HTTP/1.1 forced in Request Settings or inspect the server response.",
    },
    ErrorCodeDef {
        code: "E-HTTP-008",
        module: "HTTP",
        title: "Redirect Limit Exceeded",
        cause: "The server returned more redirect responses than the configured maximum hops.",
        remediation: "Check for a redirect loop on the server or raise maxRedirects in Request Settings.",
    },
    // Workspace & persistence (E-STORE-001..006)
    ErrorCodeDef {
        code: "E-STORE-001",
        module: "STORE",
        title: "Workspace Not Found",
        cause: "The selected workspace directory or manifest file no longer exists on disk.",
        remediation: "Re-open an existing workspace folder or remove the stale recent entry.",
    },
    ErrorCodeDef {
        code: "E-STORE-002",
        module: "STORE",
        title: "Unsupported Schema Version",
        cause: "The file was created by a newer version of Nodra - NOJ Test with an unknown schemaVersion.",
        remediation: "Upgrade Nodra - NOJ Test to edit this file; it has been opened read-only.",
    },
    ErrorCodeDef {
        code: "E-STORE-003",
        module: "STORE",
        title: "Workspace Locked by Another Process",
        cause: "Another running instance currently holds the write lock for this workspace.",
        remediation: "Close the other instance to edit, or continue browsing in read-only mode.",
    },
    ErrorCodeDef {
        code: "E-STORE-004",
        module: "STORE",
        title: "Corrupt Workspace File",
        cause: "A YAML or JSON workspace file could not be parsed due to syntax or structure errors.",
        remediation: "Fix the syntax error in the file or restore from the automatic backup.",
    },
    ErrorCodeDef {
        code: "E-STORE-005",
        module: "STORE",
        title: "Atomic Write Failed",
        cause: "Writing or renaming a temporary file failed due to permissions or disk space.",
        remediation: "Verify write permissions and available disk space on the workspace drive.",
    },
    ErrorCodeDef {
        code: "E-STORE-006",
        module: "STORE",
        title: "Secret Guard Blocked Write",
        cause: "A plaintext secret value was detected in a workspace file before saving to disk.",
        remediation: "Store the value in the Secret Store and reference it via a SecretRef or {{variable}}.",
    },
    // Secrets & redaction (E-SEC-001..005)
    ErrorCodeDef {
        code: "E-SEC-001",
        module: "SEC",
        title: "Secret Store Unavailable",
        cause: "The OS keyring service could not be accessed.",
        remediation: "Unlock the OS keychain or configure the encrypted local passphrase vault.",
    },
    ErrorCodeDef {
        code: "E-SEC-002",
        module: "SEC",
        title: "Secret Not Found",
        cause: "The referenced secret name does not have a stored value in the active scope.",
        remediation: "Set the secret value in the Environment or Secrets manager before sending.",
    },
    ErrorCodeDef {
        code: "E-SEC-003",
        module: "SEC",
        title: "Envelope Decryption Failed",
        cause: "The encrypted secret envelope failed AES-256-GCM authentication or used the wrong key.",
        remediation: "Verify the wrapping key/passphrase or re-enter the affected secret value.",
    },
    ErrorCodeDef {
        code: "E-SEC-004",
        module: "SEC",
        title: "Secret Too Short",
        cause: "The secret value is shorter than the minimum length required for safe redaction.",
        remediation: "Provide a secret value of at least 4 characters.",
    },
    ErrorCodeDef {
        code: "E-SEC-005",
        module: "SEC",
        title: "Plaintext Secret Detected",
        cause: "The secret scanner detected a credential pattern in a non-secret field.",
        remediation: "Use 'Mark as secret' to move the value into the Secret Store.",
    },
    // Variables & environments (E-VAR-001..003)
    ErrorCodeDef {
        code: "E-VAR-001",
        module: "VAR",
        title: "Unresolved Variable",
        cause: "One or more {{variable}} placeholders could not be resolved in any active scope.",
        remediation: "Define the variable in the active environment, folder, collection, or global scope.",
    },
    ErrorCodeDef {
        code: "E-VAR-002",
        module: "VAR",
        title: "Unknown Dynamic Variable",
        cause: "A {{$...}} dynamic placeholder name is not recognized.",
        remediation: "Use a supported dynamic variable such as $uuid, $timestamp, $isoTimestamp, or $randomInt.",
    },
    ErrorCodeDef {
        code: "E-VAR-003",
        module: "VAR",
        title: "Protected Environment Confirmation Required",
        cause: "Sending a mutating request against a protected environment requires explicit confirmation.",
        remediation: "Confirm the action in the protected environment prompt or switch to a non-production environment.",
    },
    // Authentication (E-AUTH-001..003)
    ErrorCodeDef {
        code: "E-AUTH-001",
        module: "AUTH",
        title: "Missing Auth Secret",
        cause: "The configured authentication scheme references a secret that has no value.",
        remediation: "Populate the password, bearer token, or API key secret in the Auth tab.",
    },
    ErrorCodeDef {
        code: "E-AUTH-002",
        module: "AUTH",
        title: "Unsupported Basic Latin-1 Character",
        cause: "HTTP Basic authentication with Latin-1 charset received a character outside U+0000..U+00FF.",
        remediation: "Switch the Basic Auth charset to UTF-8 or remove non-Latin-1 characters.",
    },
    ErrorCodeDef {
        code: "E-AUTH-003",
        module: "AUTH",
        title: "Empty API Key Name",
        cause: "API Key authentication requires a non-empty header, query parameter, or cookie name.",
        remediation: "Enter the key name in the Auth tab.",
    },
    // Module installation & gating (E-MOD-001..002)
    ErrorCodeDef {
        code: "E-MOD-001",
        module: "MOD",
        title: "Module Disabled",
        cause: "The requested Web or API module is disabled in modules.json or app settings.",
        remediation: "Enable the module in Settings, re-run the installer, or pass --allow-all-modules in CLI.",
    },
    ErrorCodeDef {
        code: "E-MOD-002",
        module: "MOD",
        title: "Invalid Module Configuration",
        cause: "At least one module (Web or API) must remain enabled.",
        remediation: "Keep either Web Test or API Test enabled in Settings.",
    },
    // Signature generation & verification (E-SIG-001..006)
    ErrorCodeDef {
        code: "E-SIG-001",
        module: "SIG",
        title: "Invalid PEM Private Key",
        cause: "The supplied private key is not a valid PEM-encoded PKCS#1 or PKCS#8 RSA key.",
        remediation: "Export a valid RSA private key in PEM format and re-import it.",
    },
    ErrorCodeDef {
        code: "E-SIG-002",
        module: "SIG",
        title: "Wrong Private Key Passphrase",
        cause: "The encrypted PEM private key could not be decrypted with the provided passphrase.",
        remediation: "Verify the private key passphrase and try importing again.",
    },
    ErrorCodeDef {
        code: "E-SIG-003",
        module: "SIG",
        title: "Unsupported Private Key Type",
        cause: "The private key algorithm or PEM encryption cipher is not supported for RSA PKCS#1 v1.5 signing.",
        remediation: "Convert the key to an RSA PKCS#8 key encrypted with AES-256-CBC (openssl pkcs8 -topk8 -v2 aes-256-cbc).",
    },
    ErrorCodeDef {
        code: "E-SIG-004",
        module: "SIG",
        title: "Missing Signing Secret",
        cause: "The active signature profile references a signing secret or private key that has no value.",
        remediation: "Configure the signing secret or import the RSA private key in the Signature tab.",
    },
    ErrorCodeDef {
        code: "E-SIG-005",
        module: "SIG",
        title: "Signing Transform Failed",
        cause: "A component transform in the signature pipeline failed (for example invalid JSON or invalid hex input).",
        remediation: "Inspect the component input and transform chain in the Signature preview.",
    },
    ErrorCodeDef {
        code: "E-SIG-006",
        module: "SIG",
        title: "Body Placement Invalid JSON",
        cause: "Signature placement targets a JSON body field, but the request body is not a valid JSON object.",
        remediation: "Ensure the request body is a valid JSON object or change the signature placement target.",
    },
];

/// Looks up an error code definition by exact code string (e.g. `"E-HTTP-001"`).
pub fn lookup_error_code(code: &str) -> Option<&'static ErrorCodeDef> {
    ERROR_CODES.iter().find(|def| def.code == code)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn registry_has_unique_codes_and_lookup_works() {
        let mut seen = BTreeSet::new();
        for def in ERROR_CODES {
            assert!(seen.insert(def.code), "duplicate error code {}", def.code);
            assert!(!def.title.is_empty());
            assert!(!def.cause.is_empty());
            assert!(!def.remediation.is_empty());
            assert_eq!(lookup_error_code(def.code), Some(def));
        }

        for expected in [
            "E-HTTP-001",
            "E-HTTP-008",
            "E-STORE-001",
            "E-STORE-006",
            "E-SEC-001",
            "E-SEC-005",
            "E-VAR-001",
            "E-VAR-003",
            "E-AUTH-001",
            "E-AUTH-003",
            "E-MOD-001",
            "E-MOD-002",
            "E-SIG-001",
            "E-SIG-006",
        ] {
            assert!(lookup_error_code(expected).is_some(), "missing {expected}");
        }
        assert!(lookup_error_code("E-UNKNOWN-999").is_none());
    }
}
