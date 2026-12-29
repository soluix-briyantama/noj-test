//! Core HTTP authentication schemes and registry (#704, #712, #713, #714, #717).

use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::api::secrets::SecretRef;

fn default_bearer_prefix() -> String {
    "Bearer".to_owned()
}

/// Character encoding used for HTTP Basic authentication credentials (`AR14.13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BasicCharset {
    #[default]
    Utf8,
    Latin1,
}

/// Placement target for API Key authentication.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ApiKeyPlacement {
    #[default]
    Header,
    Query,
    Cookie,
}

/// Serializable authentication configuration stored in YAML (references secrets by name only).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AuthConfig {
    #[default]
    Inherit,
    None,
    Basic {
        username: String,
        password_ref: SecretRef,
        #[serde(default)]
        charset: BasicCharset,
    },
    Bearer {
        token_ref: SecretRef,
        #[serde(default = "default_bearer_prefix")]
        prefix: String,
    },
    ApiKey {
        key: String,
        value_ref: SecretRef,
        #[serde(default)]
        placement: ApiKeyPlacement,
    },
}

impl AuthConfig {
    pub fn scheme_id(&self) -> &'static str {
        match self {
            Self::Inherit => "inherit",
            Self::None => "none",
            Self::Basic { .. } => "basic",
            Self::Bearer { .. } => "bearer",
            Self::ApiKey { .. } => "apiKey",
        }
    }
}

/// Mutable outbound request target mutated by an `AuthScheme`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuthApplyTarget {
    pub headers: Vec<(String, String)>,
    pub query: Vec<(String, String)>,
    pub cookies: Vec<(String, String)>,
}

/// Errors produced when applying an authentication scheme.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AuthError {
    #[error("missing secret value for '{0}'")]
    MissingSecret(String),
    #[error("character '{ch}' (U+{codepoint:04X}) cannot be encoded as ISO-8859-1 (Latin-1)")]
    UnsupportedCharsetChar { ch: char, codepoint: u32 },
    #[error("auth scheme mismatch: expected '{expected}', got '{actual}'")]
    SchemeMismatch {
        expected: &'static str,
        actual: &'static str,
    },
    #[error("API key name must not be empty")]
    EmptyKey,
    #[error("unknown auth scheme '{0}'")]
    UnknownScheme(String),
}

/// Pluggable authentication scheme contract.
pub trait AuthScheme: Send + Sync {
    fn id(&self) -> &'static str;

    fn apply(
        &self,
        cfg: &AuthConfig,
        resolve_secret: &dyn Fn(&SecretRef) -> Option<String>,
        target: &mut AuthApplyTarget,
    ) -> Result<(), AuthError>;
}

/// No-op authentication scheme (`AuthConfig::None` / `AuthConfig::Inherit`).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoAuthScheme;

impl AuthScheme for NoAuthScheme {
    fn id(&self) -> &'static str {
        "none"
    }

    fn apply(
        &self,
        cfg: &AuthConfig,
        _resolve_secret: &dyn Fn(&SecretRef) -> Option<String>,
        _target: &mut AuthApplyTarget,
    ) -> Result<(), AuthError> {
        match cfg {
            AuthConfig::None | AuthConfig::Inherit => Ok(()),
            other => Err(AuthError::SchemeMismatch {
                expected: self.id(),
                actual: other.scheme_id(),
            }),
        }
    }
}

/// HTTP Basic authentication scheme (UTF-8 or ISO-8859-1/Latin-1).
#[derive(Debug, Default, Clone, Copy)]
pub struct BasicAuthScheme;

impl AuthScheme for BasicAuthScheme {
    fn id(&self) -> &'static str {
        "basic"
    }

    fn apply(
        &self,
        cfg: &AuthConfig,
        resolve_secret: &dyn Fn(&SecretRef) -> Option<String>,
        target: &mut AuthApplyTarget,
    ) -> Result<(), AuthError> {
        let AuthConfig::Basic {
            username,
            password_ref,
            charset,
        } = cfg
        else {
            return Err(AuthError::SchemeMismatch {
                expected: self.id(),
                actual: cfg.scheme_id(),
            });
        };

        let password = resolve_secret(password_ref)
            .ok_or_else(|| AuthError::MissingSecret(password_ref.name.clone()))?;
        let combined = format!("{username}:{password}");

        let encoded = match charset {
            BasicCharset::Utf8 => BASE64_STANDARD.encode(combined.as_bytes()),
            BasicCharset::Latin1 => {
                let mut bytes = Vec::with_capacity(combined.len());
                for ch in combined.chars() {
                    let cp = ch as u32;
                    if cp > 0xFF {
                        return Err(AuthError::UnsupportedCharsetChar { ch, codepoint: cp });
                    }
                    bytes.push(cp as u8);
                }
                BASE64_STANDARD.encode(&bytes)
            }
        };

        target
            .headers
            .push(("Authorization".to_owned(), format!("Basic {encoded}")));
        Ok(())
    }
}

/// HTTP Bearer (or custom-prefixed token) authentication scheme.
#[derive(Debug, Default, Clone, Copy)]
pub struct BearerAuthScheme;

impl AuthScheme for BearerAuthScheme {
    fn id(&self) -> &'static str {
        "bearer"
    }

    fn apply(
        &self,
        cfg: &AuthConfig,
        resolve_secret: &dyn Fn(&SecretRef) -> Option<String>,
        target: &mut AuthApplyTarget,
    ) -> Result<(), AuthError> {
        let AuthConfig::Bearer { token_ref, prefix } = cfg else {
            return Err(AuthError::SchemeMismatch {
                expected: self.id(),
                actual: cfg.scheme_id(),
            });
        };

        let token = resolve_secret(token_ref)
            .ok_or_else(|| AuthError::MissingSecret(token_ref.name.clone()))?;
        let header_value = if prefix.trim().is_empty() {
            token
        } else {
            format!("{} {token}", prefix.trim())
        };
        target
            .headers
            .push(("Authorization".to_owned(), header_value));
        Ok(())
    }
}

/// API Key authentication scheme (Header, Query, or Cookie placement).
#[derive(Debug, Default, Clone, Copy)]
pub struct ApiKeyAuthScheme;

impl AuthScheme for ApiKeyAuthScheme {
    fn id(&self) -> &'static str {
        "apiKey"
    }

    fn apply(
        &self,
        cfg: &AuthConfig,
        resolve_secret: &dyn Fn(&SecretRef) -> Option<String>,
        target: &mut AuthApplyTarget,
    ) -> Result<(), AuthError> {
        let AuthConfig::ApiKey {
            key,
            value_ref,
            placement,
        } = cfg
        else {
            return Err(AuthError::SchemeMismatch {
                expected: self.id(),
                actual: cfg.scheme_id(),
            });
        };

        if key.trim().is_empty() {
            return Err(AuthError::EmptyKey);
        }
        let value = resolve_secret(value_ref)
            .ok_or_else(|| AuthError::MissingSecret(value_ref.name.clone()))?;

        match placement {
            ApiKeyPlacement::Header => target.headers.push((key.clone(), value)),
            ApiKeyPlacement::Query => target.query.push((key.clone(), value)),
            ApiKeyPlacement::Cookie => target.cookies.push((key.clone(), value)),
        }
        Ok(())
    }
}

/// Registry dispatching `AuthConfig` variants to their `AuthScheme` implementations.
pub struct AuthRegistry {
    schemes: BTreeMap<&'static str, Box<dyn AuthScheme>>,
}

impl Default for AuthRegistry {
    fn default() -> Self {
        let mut reg = Self {
            schemes: BTreeMap::new(),
        };
        reg.register(Box::new(NoAuthScheme));
        reg.register(Box::new(BasicAuthScheme));
        reg.register(Box::new(BearerAuthScheme));
        reg.register(Box::new(ApiKeyAuthScheme));
        reg
    }
}

impl AuthRegistry {
    pub fn register(&mut self, scheme: Box<dyn AuthScheme>) {
        self.schemes.insert(scheme.id(), scheme);
    }

    pub fn get(&self, id: &str) -> Option<&dyn AuthScheme> {
        self.schemes.get(id).map(Box::as_ref)
    }

    pub fn apply(
        &self,
        cfg: &AuthConfig,
        resolve_secret: &dyn Fn(&SecretRef) -> Option<String>,
        target: &mut AuthApplyTarget,
    ) -> Result<(), AuthError> {
        if matches!(cfg, AuthConfig::Inherit | AuthConfig::None) {
            return Ok(());
        }
        let id = cfg.scheme_id();
        let scheme = self
            .get(id)
            .ok_or_else(|| AuthError::UnknownScheme(id.to_owned()))?;
        scheme.apply(cfg, resolve_secret, target)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn resolver(secret: &'static str) -> impl Fn(&SecretRef) -> Option<String> {
        move |r| {
            if r.name == "missing" {
                None
            } else {
                Some(secret.to_owned())
            }
        }
    }

    #[test]
    fn basic_auth_utf8_and_latin1() {
        let reg = AuthRegistry::default();

        // UTF-8 with non-ASCII character
        let cfg_utf8 = AuthConfig::Basic {
            username: "aladdin".to_owned(),
            password_ref: SecretRef::new("pw"),
            charset: BasicCharset::Utf8,
        };
        let mut target = AuthApplyTarget::default();
        reg.apply(&cfg_utf8, &resolver("café"), &mut target)
            .unwrap();
        assert_eq!(
            target.headers,
            vec![(
                "Authorization".to_owned(),
                format!(
                    "Basic {}",
                    BASE64_STANDARD.encode("aladdin:café".as_bytes())
                )
            )]
        );

        // Latin-1 encodes U+00E9 ('é') as single byte 0xE9
        let cfg_latin1 = AuthConfig::Basic {
            username: "aladdin".to_owned(),
            password_ref: SecretRef::new("pw"),
            charset: BasicCharset::Latin1,
        };
        let mut target_l1 = AuthApplyTarget::default();
        reg.apply(&cfg_latin1, &resolver("café"), &mut target_l1)
            .unwrap();
        let expected_bytes = b"aladdin:caf\xe9";
        assert_eq!(
            target_l1.headers,
            vec![(
                "Authorization".to_owned(),
                format!("Basic {}", BASE64_STANDARD.encode(expected_bytes))
            )]
        );

        // Latin-1 rejects codepoint > U+00FF
        let mut target_err = AuthApplyTarget::default();
        let err = reg
            .apply(&cfg_latin1, &resolver("emoji😀"), &mut target_err)
            .unwrap_err();
        assert!(matches!(
            err,
            AuthError::UnsupportedCharsetChar { ch: '😀', .. }
        ));
    }

    #[test]
    fn bearer_and_api_key_placements() {
        let reg = AuthRegistry::default();

        let bearer = AuthConfig::Bearer {
            token_ref: SecretRef::new("tok"),
            prefix: "Token".to_owned(),
        };
        let mut target = AuthApplyTarget::default();
        reg.apply(&bearer, &resolver("abc123"), &mut target)
            .unwrap();
        assert_eq!(
            target.headers,
            vec![("Authorization".to_owned(), "Token abc123".to_owned())]
        );

        for (placement, check) in [
            (ApiKeyPlacement::Header, "header"),
            (ApiKeyPlacement::Query, "query"),
            (ApiKeyPlacement::Cookie, "cookie"),
        ] {
            let api_key = AuthConfig::ApiKey {
                key: "X-Key".to_owned(),
                value_ref: SecretRef::new("k"),
                placement,
            };
            let mut t = AuthApplyTarget::default();
            reg.apply(&api_key, &resolver("val99"), &mut t).unwrap();
            match check {
                "header" => assert_eq!(t.headers, vec![("X-Key".to_owned(), "val99".to_owned())]),
                "query" => assert_eq!(t.query, vec![("X-Key".to_owned(), "val99".to_owned())]),
                "cookie" => assert_eq!(t.cookies, vec![("X-Key".to_owned(), "val99".to_owned())]),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn missing_secret_and_empty_key_errors() {
        let reg = AuthRegistry::default();
        let mut target = AuthApplyTarget::default();

        let missing = AuthConfig::Bearer {
            token_ref: SecretRef::new("missing"),
            prefix: "Bearer".to_owned(),
        };
        assert_eq!(
            reg.apply(&missing, &resolver("x"), &mut target),
            Err(AuthError::MissingSecret("missing".to_owned()))
        );

        let empty_key = AuthConfig::ApiKey {
            key: "   ".to_owned(),
            value_ref: SecretRef::new("k"),
            placement: ApiKeyPlacement::Header,
        };
        assert_eq!(
            reg.apply(&empty_key, &resolver("x"), &mut target),
            Err(AuthError::EmptyKey)
        );
    }
}
