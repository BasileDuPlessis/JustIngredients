//! The `/v1` API as the core reads it (ADR 2): DTOs written by hand, checked against
//! `contracts/openapi.yaml` by `tests/contract.rs`. They never cross the FFI: the core turns
//! them into its cached types (`ops`) and its views.
//!
//! Tolerant reading: unknown fields are ignored, and a field newer than the oldest server the
//! app talks to is an `Option` or has a default.

use crux_http::{HttpError, Response, Url};
use serde::Deserialize;

/// `GET /v1/me`. The values stay text: a value a newer server adds falls back to the default.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub lang: String,
    pub unit_view: String,
}

/// `GET /v1/recipes`.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RecipeList {
    pub recipes: Vec<PageEntry>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// A recipe of a [`RecipeList`]. `updated_at` is not read: the card's `ETag` says whether it
/// changed.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PageEntry {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub memo: Option<String>,
}

/// `GET /v1/recipes/{id}`. Only what is saved is read (`stored`, `english_recipe`): the phone
/// shows the measures itself, in any view and scale, also offline.
#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct RecipeView {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub memo: Option<String>,
    /// Since 2026-12-17; older servers do not send it.
    #[serde(default)]
    pub english_recipe: Option<bool>,
    pub ingredients: Vec<ShownIngredient>,
    #[serde(default)]
    pub linked: Vec<RecipeEntry>,
}

#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct ShownIngredient {
    pub name: String,
    pub stored: StoredMeasure,
}

#[derive(Deserialize, Debug, Clone, PartialEq)]
pub struct StoredMeasure {
    #[serde(default)]
    pub quantity: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct RecipeEntry {
    pub id: i64,
    pub name: String,
}

/// An `application/problem+json` refusal: only its stable `code` is acted on.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    #[serde(default)]
    pub code: String,
}

/// `POST /oauth/token`, answered.
#[derive(Deserialize, Clone, PartialEq, Eq)]
pub struct TokenAnswer {
    pub access_token: String,
    /// Always sent by our server; without it the old refresh token is kept.
    #[serde(default)]
    pub refresh_token: Option<String>,
}

impl std::fmt::Debug for TokenAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TokenAnswer { .. }")
    }
}

/// An HTTP answer as the core acts on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// 2xx: the body and the `ETag`, if any.
    Ok { body: Vec<u8>, etag: Option<String> },
    /// 304.
    NotModified,
    /// 401: the access token is no longer good.
    Unauthorized,
    /// Any other refusal: the status and the problem's `code` (empty if unreadable).
    Refused { status: u16, code: String },
    /// No answer: no network, a timeout, the request not sent.
    Offline,
}

impl Reply {
    /// Reads an answer of `crux_http`, which turns every 4xx and 5xx into an error; a 304
    /// is an `Ok` with an empty body (since `crux_http` 0.20.1), so it is read here.
    pub fn from_http(result: crux_http::Result<Response<Vec<u8>>>) -> Self {
        match result {
            Ok(response) if response.status().as_u16() == 304 => Self::NotModified,
            Ok(mut response) => Self::Ok {
                etag: response
                    .header("etag")
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_string),
                body: response.take_body().unwrap_or_default(),
            },
            Err(error) => Self::from_error(&error),
        }
    }

    fn from_error(error: &HttpError) -> Self {
        match error.code() {
            Some(304) => Self::NotModified,
            Some(401) => Self::Unauthorized,
            Some(status) => Self::Refused {
                status,
                code: error
                    .body_json::<Problem>()
                    .map(|problem| problem.code)
                    .ok()
                    .filter(|code| !code.is_empty())
                    // OAuth's token endpoint answers `{"error": "invalid_grant"}`
                    .or_else(|| {
                        error
                            .body_json::<OAuthError>()
                            .ok()
                            .map(|oauth| oauth.error)
                    })
                    .unwrap_or_default(),
            },
            None => {
                tracing::info!(error = %error, "no answer");
                Self::Offline
            }
        }
    }

    /// The body as `T`; `None` (logged) if it does not read.
    #[must_use]
    pub fn json<T: serde::de::DeserializeOwned>(body: &[u8]) -> Option<T> {
        serde_json::from_slice(body)
            .inspect_err(|error| tracing::warn!(error = %error, "unreadable answer"))
            .ok()
    }
}

#[derive(Deserialize)]
struct OAuthError {
    error: String,
}

/// The server the app talks to: an origin, `https://` only (ADR 1, rule 3), except in
/// development builds (`dev-http`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    origin: Url,
}

impl Server {
    /// `None` for anything but a bare origin ("<https://just-ingredients.fly.dev>").
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let origin = Url::parse(text).ok()?;
        let scheme_allowed =
            origin.scheme() == "https" || (cfg!(feature = "dev-http") && origin.scheme() == "http");
        let bare = origin.host_str().is_some()
            && origin.path() == "/"
            && origin.query().is_none()
            && origin.fragment().is_none()
            && origin.username().is_empty()
            && origin.password().is_none();
        (scheme_allowed && bare).then_some(Self { origin })
    }

    /// "<https://just-ingredients.fly.dev">: the OAuth issuer, and the base of the client ids.
    #[must_use]
    pub fn issuer(&self) -> String {
        self.origin.as_str().trim_end_matches('/').to_string()
    }

    /// `path` (absolute) on the server, with `query`.
    #[must_use]
    pub fn url(&self, path: &str, query: &[(&str, &str)]) -> Option<Url> {
        let mut url = self.origin.join(path).ok()?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Some(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bare_https_origin_is_a_server() {
        assert!(Server::parse("https://just-ingredients.fly.dev").is_some());
        assert!(Server::parse("https://just-ingredients.fly.dev/").is_some());
        assert_eq!(
            Server::parse("http://localhost:8787").is_some(),
            cfg!(feature = "dev-http")
        );
        for refused in [
            "",
            "pas une url",
            "https://x.dev/v1",
            "https://x.dev/?a=1",
            "https://user@x.dev",
            "ftp://x.dev",
        ] {
            assert!(Server::parse(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn urls_are_on_the_server() -> Result<(), String> {
        let server = Server::parse("https://x.dev").ok_or("server")?;
        assert_eq!(server.issuer(), "https://x.dev");
        let url = server
            .url("/v1/recipes", &[("q", "tarte & pommes")])
            .ok_or("url")?;
        assert_eq!(url.as_str(), "https://x.dev/v1/recipes?q=tarte+%26+pommes");
        Ok(())
    }
}
