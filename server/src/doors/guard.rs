//! What every request through a door passes before the engine (`specs/tasks/engine-api.md`,
//! §7), in this order:
//!
//! 1. a request announcing a body over the limit is refused (`413`);
//! 2. a personal key, or anything that is not an OAuth access token, from an address with too
//!    many failed authentications in the last minute is refused (`429`), before it is looked
//!    up: keys are not guessed, nor the database worn out. An OAuth access token never is: the
//!    users of one assistant share its addresses, and one of them must not lock out the others;
//! 3. the `Authorization: Bearer` token must be an active personal key of this realm, or an
//!    OAuth access token for this door's resource, allowing the door's scope (`401` with
//!    `WWW-Authenticate`). Counted as a failure of the address: an unknown key or malformed
//!    token only; not a missing header (every OAuth client starts so), nor any access token;
//! 4. at most so many requests a minute per key or grant (`429`);
//! 5. at most so many requests at once for all doors (`503` after a short wait): the bot keeps
//!    its database connections;
//! 6. a request that takes too long is cut (`504`).
//!
//! The request then reaches the door with the [`Authenticated`] token in its extensions and
//! without its `Authorization` header. One log line per request: door, status, duration, key or
//! grant (`key:3`, `grant:7`); never the path's query, the body nor the token.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use tokio::sync::Semaphore;

use crate::engine::tokens::{self, Authenticated, Checked, Credential, Realm};
use crate::observability::server::{RateLimiter, client_key};

/// The limits of a door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub per_token_per_minute: u32,
    pub failures_per_address_per_minute: u32,
    pub max_in_flight: usize,
    /// How long a request waits for a free place before `503`.
    pub wait_for_place: Duration,
    pub timeout: Duration,
    pub max_body_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            per_token_per_minute: 60,
            failures_per_address_per_minute: 10,
            // The bot's pool has 10 connections
            max_in_flight: 4,
            wait_for_place: Duration::from_secs(2),
            timeout: Duration::from_secs(10),
            max_body_bytes: 64 * 1024,
        }
    }
}

/// What the guard needs, shared by its requests.
#[derive(Debug)]
pub struct Guard {
    pool: PgPool,
    realm: Realm,
    /// The name of the door, in logs and metrics (`"mcp"`).
    door: &'static str,
    /// What a token must allow (`tokens::SCOPE_RECIPES_READ`).
    scope: &'static str,
    limits: Limits,
    /// The `WWW-Authenticate` of a refused token: `Bearer`, with where to sign in when the door
    /// has an authorization server (`oauth::OAuthSettings::challenge`).
    challenge: HeaderValue,
    /// The resource OAuth access tokens must be for; none: they are refused.
    resource: Option<String>,
    /// Refusals as `application/problem+json` (`/v1`), else as text (`/mcp`).
    problems: bool,
    per_token: RateLimiter,
    failures: RateLimiter,
    in_flight: Arc<Semaphore>,
}

impl Guard {
    pub fn new(
        pool: PgPool,
        realm: Realm,
        door: &'static str,
        scope: &'static str,
        limits: Limits,
        oauth: Option<(&super::oauth::OAuthSettings, super::oauth::Resource)>,
    ) -> Arc<Self> {
        Self::build(pool, realm, door, scope, limits, oauth, false)
    }

    fn build(
        pool: PgPool,
        realm: Realm,
        door: &'static str,
        scope: &'static str,
        limits: Limits,
        oauth: Option<(&super::oauth::OAuthSettings, super::oauth::Resource)>,
        problems: bool,
    ) -> Arc<Self> {
        let challenge = oauth
            .and_then(|(oauth, resource)| HeaderValue::from_str(&oauth.challenge(resource)).ok())
            .unwrap_or_else(|| HeaderValue::from_static("Bearer"));
        let resource = oauth.map(|(oauth, resource)| oauth.resource_url(resource));
        Arc::new(Self {
            pool,
            realm,
            door,
            scope,
            challenge,
            resource,
            problems,
            per_token: RateLimiter::new(limits.per_token_per_minute, 60),
            failures: RateLimiter::new(limits.failures_per_address_per_minute, 60),
            in_flight: Arc::new(Semaphore::new(limits.max_in_flight)),
            limits,
        })
    }
}

impl Guard {
    /// [`Guard::new`], its refusals as `application/problem+json` (the `/v1` door).
    pub fn with_problems(
        pool: PgPool,
        realm: Realm,
        door: &'static str,
        scope: &'static str,
        limits: Limits,
        oauth: Option<(&super::oauth::OAuthSettings, super::oauth::Resource)>,
    ) -> Arc<Self> {
        Self::build(pool, realm, door, scope, limits, oauth, true)
    }
}

/// `routes` behind the guard.
pub fn guarded(routes: Router, guard: Arc<Guard>) -> Router {
    routes.layer(axum::middleware::from_fn_with_state(guard, check))
}

async fn check(
    State(guard): State<Arc<Guard>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let started = Instant::now();
    let (response, credential) = pass(&guard, peer, request, next).await;
    let status = response.status().as_u16();
    crate::observability::api_request(guard.door, status, started.elapsed());
    tracing::info!(
        door = guard.door,
        status,
        duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        credential = credential.map(|credential| credential.to_string()),
        "Door request"
    );
    response
}

/// The steps of the module's documentation; returns the answer and the key or grant once known.
async fn pass(
    guard: &Guard,
    peer: SocketAddr,
    mut request: Request,
    next: Next,
) -> (Response, Option<Credential>) {
    let address = client_key(request.headers(), peer.ip());
    if announced_length(request.headers())
        .is_some_and(|length| length > guard.limits.max_body_bytes)
    {
        return (
            guard.refusal(
                StatusCode::PAYLOAD_TOO_LARGE,
                "too_large",
                "Request too large",
            ),
            None,
        );
    }
    let presented = bearer(request.headers());
    let access_token = guard.resource.is_some()
        && presented
            .is_some_and(|presented| tokens::has_shape(presented, guard.realm.access_prefix()));
    if presented.is_some() && !access_token && !guard.failures.has_room(&address) {
        return (
            guard.refusal(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many failed attempts",
            ),
            None,
        );
    }
    let checked = match presented {
        Some(presented) => {
            tokens::check(
                &guard.pool,
                guard.realm,
                presented,
                guard.resource.as_deref(),
            )
            .await
        }
        None => Ok(Checked::Known),
    };
    let authenticated: Authenticated = match checked {
        Ok(Checked::Valid(authenticated)) if authenticated.allows(guard.scope) => authenticated,
        Ok(Checked::Valid(_) | Checked::Known) => {
            return (guard.unauthorized(), None);
        }
        Ok(Checked::Unknown) => {
            if !access_token {
                guard.failures.is_allowed(&address);
            }
            return (guard.unauthorized(), None);
        }
        Err(error) => {
            tracing::warn!(error = %error, door = guard.door, "Could not check a token");
            return (
                guard.refusal(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "unavailable",
                    "Unavailable",
                ),
                None,
            );
        }
    };
    let credential = Some(authenticated.credential);
    if !guard
        .per_token
        .is_allowed(&authenticated.credential.to_string())
    {
        return (
            guard.refusal(
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many requests",
            ),
            credential,
        );
    }
    let place = tokio::time::timeout(
        guard.limits.wait_for_place,
        Arc::clone(&guard.in_flight).acquire_owned(),
    )
    .await;
    let Ok(Ok(_place)) = place else {
        return (
            guard.refusal(StatusCode::SERVICE_UNAVAILABLE, "busy", "Busy"),
            credential,
        );
    };
    request.headers_mut().remove(header::AUTHORIZATION);
    request.extensions_mut().insert(authenticated);
    match tokio::time::timeout(guard.limits.timeout, next.run(request)).await {
        Ok(response) => (response, credential),
        Err(_) => (
            guard.refusal(StatusCode::GATEWAY_TIMEOUT, "timeout", "Timeout"),
            credential,
        ),
    }
}

/// The token of `Authorization: Bearer <token>` (the scheme in any case), if any.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| token.trim())
        .filter(|token| !token.is_empty())
}

fn announced_length(headers: &HeaderMap) -> Option<u64> {
    headers
        .get(header::CONTENT_LENGTH)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

impl Guard {
    /// A refusal: `text` for the MCP door, a problem with `code` for `/v1`.
    fn refusal(&self, status: StatusCode, code: &'static str, text: &'static str) -> Response {
        if self.problems {
            super::problem::Problem::new(status, code, text).into_response()
        } else {
            (status, text).into_response()
        }
    }

    fn unauthorized(&self) -> Response {
        let mut response = self.refusal(StatusCode::UNAUTHORIZED, "unauthorized", "Unauthorized");
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, self.challenge.clone());
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(header::AUTHORIZATION, value);
        }
        headers
    }

    #[test]
    fn the_token_is_read_from_a_bearer_header() {
        assert_eq!(bearer(&headers("Bearer ji_abc")), Some("ji_abc"));
        assert_eq!(bearer(&headers("bearer  ji_abc ")), Some("ji_abc"));
        assert_eq!(bearer(&headers("Basic dXNlcjpwYXNz")), None);
        assert_eq!(bearer(&headers("Bearer ")), None);
        assert_eq!(bearer(&headers("ji_abc")), None);
        assert_eq!(bearer(&HeaderMap::new()), None);
    }

    #[test]
    fn the_default_limits_keep_the_bots_connections() {
        let limits = Limits::default();
        assert!(
            limits.max_in_flight < 10,
            "the bot's pool has 10 connections"
        );
        assert_eq!(limits.per_token_per_minute, 60);
        assert_eq!(limits.max_body_bytes, 65_536);
    }
}
