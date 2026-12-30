use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::IpAddr;

/// Shared admin-token check for privileged endpoints.
///
/// A token is required unless local development explicitly opts out on a
/// loopback listener. All privileged routes share the same policy.
#[derive(Clone)]
pub struct AdminAuth {
    token: Option<String>,
}

pub type ApiError = (StatusCode, Json<Value>);

impl AdminAuth {
    pub fn from_env(bind: IpAddr) -> anyhow::Result<Self> {
        Self::from_settings(
            std::env::var("ADMIN_TOKEN").ok().as_deref(),
            std::env::var("ECORIGHT_INSECURE_LOCAL_ADMIN").as_deref() == Ok("true"),
            bind,
        )
    }

    fn from_settings(
        token: Option<&str>,
        insecure_local: bool,
        bind: IpAddr,
    ) -> anyhow::Result<Self> {
        let token = token
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        anyhow::ensure!(
            !insecure_local || bind.is_loopback(),
            "ECORIGHT_INSECURE_LOCAL_ADMIN=true requires a loopback ECORIGHT_BIND"
        );
        anyhow::ensure!(
            token.is_some() || insecure_local,
            "ADMIN_TOKEN is required; generate one with openssl rand -hex 24. For local development only, set ECORIGHT_INSECURE_LOCAL_ADMIN=true on a loopback listener."
        );
        Ok(Self { token })
    }

    pub fn enabled(&self) -> bool {
        self.token.is_some()
    }

    pub fn is_allowed(&self, headers: &HeaderMap, _query: &HashMap<String, String>) -> bool {
        match &self.token {
            None => true,
            Some(expected) => {
                let supplied = headers
                    .get("x-admin-token")
                    .and_then(|value| value.to_str().ok());
                supplied.map(|value| value == *expected).unwrap_or(false)
            }
        }
    }

    pub fn check(
        &self,
        headers: &HeaderMap,
        query: &HashMap<String, String>,
    ) -> Result<(), ApiError> {
        if self.is_allowed(headers, query) {
            Ok(())
        } else {
            Err((
                StatusCode::UNAUTHORIZED,
                Json(json!({
                    "success": false,
                    "error": "Unauthorized: a valid admin token is required."
                })),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_blank_token_is_rejected_by_default() {
        for token in [None, Some(""), Some("  ")] {
            assert!(AdminAuth::from_settings(token, false, "127.0.0.1".parse().unwrap()).is_err());
        }
    }

    #[test]
    fn insecure_development_requires_loopback() {
        for bind in ["127.0.0.1", "::1"] {
            let auth = AdminAuth::from_settings(None, true, bind.parse().unwrap()).unwrap();
            assert!(!auth.enabled());
            assert!(auth.is_allowed(&HeaderMap::new(), &HashMap::new()));
        }
        for bind in ["0.0.0.0", "192.168.1.100", "::"] {
            assert!(AdminAuth::from_settings(None, true, bind.parse().unwrap()).is_err());
        }
    }

    #[test]
    fn token_auth_rejects_missing_and_wrong_credentials() {
        let auth = AdminAuth::from_settings(Some("test-secret"), false, "0.0.0.0".parse().unwrap())
            .unwrap();
        let mut headers = HeaderMap::new();
        assert!(auth.enabled());
        assert!(!auth.is_allowed(&headers, &HashMap::new()));
        headers.insert("x-admin-token", "wrong".parse().unwrap());
        assert!(!auth.is_allowed(&headers, &HashMap::new()));
        headers.insert("x-admin-token", "test-secret".parse().unwrap());
        assert!(auth.is_allowed(&headers, &HashMap::new()));
        let query = HashMap::from([("token".into(), "test-secret".into())]);
        // URL credentials leak into logs and must never authorize requests.
        assert!(!auth.is_allowed(&HeaderMap::new(), &query));
        headers.insert("x-admin-token", "wrong".parse().unwrap());
        assert!(!auth.is_allowed(&headers, &query));
    }
}
