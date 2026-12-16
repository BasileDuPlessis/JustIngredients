//! OAuth 2.1 for the MCP door and the HTTP API (`specs/tasks/oauth.md`,
//! `specs/tasks/mobile-app.md` M4): claude.ai and ChatGPT reach `/mcp`, the mobile apps `/v1`,
//! without a key, the user signing in with Telegram. The bot is both the protected resources and
//! their authorization server, on one origin.
//!
//! This module serves the discovery documents ([`metadata`]), the authorization server
//! ([`server`]) for the allowed clients ([`clients`]), users signing in with Telegram
//! ([`telegram`]), and what the apps' sign-in needs on our origin ([`app`]). Mounted only when
//! the Telegram login is configured.

pub mod app;
pub mod clients;
pub mod metadata;
pub mod page;
pub mod server;
pub mod telegram;

pub use clients::Resource;

/// How often the sign-ins, codes and tokens that can no longer be used are deleted.
const PURGE_EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 3600);

/// Deletes, every few hours, what OAuth can no longer use (`engine::oauth::purge`); runs while
/// the bot does.
pub async fn run_purge(pool: sqlx::PgPool) {
    let mut every = tokio::time::interval(PURGE_EVERY);
    loop {
        every.tick().await;
        match crate::engine::oauth::purge(&pool).await {
            Ok(0) => {}
            Ok(deleted) => tracing::info!(deleted, "Purged expired OAuth rows"),
            Err(error) => tracing::warn!(error = %error, "Could not purge expired OAuth rows"),
        }
    }
}

/// The addresses OAuth is about, from the app's public host, and the clients allowed there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuthSettings {
    /// The authorization server's issuer: the origin, without a path or a trailing slash
    /// (`https://just-ingredients.fly.dev`). Compared as an exact string by clients.
    pub issuer: String,
    /// The allowed clients ([`clients::for_issuer`]).
    pub clients: Vec<clients::Client>,
}

impl OAuthSettings {
    /// For the app served at `https://{host}`.
    pub fn for_host(host: &str) -> Self {
        let issuer = format!("https://{host}");
        let clients = clients::for_issuer(&issuer);
        Self { issuer, clients }
    }

    /// The allowed client of `id`, if any.
    pub fn client(&self, id: &str) -> Option<&clients::Client> {
        self.clients.iter().find(|client| client.id == id)
    }

    /// A protected resource's URL, as the user enters it in Claude or ChatGPT for `/mcp`.
    pub fn resource_url(&self, resource: Resource) -> String {
        format!("{}{}", self.issuer, resource.path())
    }

    /// The URL of a resource's metadata (RFC 9728, the well-known path inserted before the
    /// resource's path).
    pub fn resource_metadata_url(&self, resource: Resource) -> String {
        format!(
            "{}/.well-known/oauth-protected-resource{}",
            self.issuer,
            resource.path()
        )
    }

    /// The `WWW-Authenticate` value of a 401 from a resource's door: where to discover how to
    /// sign in, and the scope needed to start.
    pub fn challenge(&self, resource: Resource) -> String {
        format!(
            "Bearer resource_metadata=\"{}\", scope=\"{}\"",
            self.resource_metadata_url(resource),
            crate::engine::tokens::SCOPE_RECIPES_READ
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_addresses_come_from_the_host_without_trailing_slash() {
        let settings = OAuthSettings::for_host("just-ingredients.fly.dev");
        assert_eq!(settings.issuer, "https://just-ingredients.fly.dev");
        assert_eq!(
            settings.resource_url(Resource::Mcp),
            "https://just-ingredients.fly.dev/mcp"
        );
        assert_eq!(
            settings.resource_url(Resource::Api),
            "https://just-ingredients.fly.dev/v1"
        );
        assert_eq!(
            settings.resource_metadata_url(Resource::Api),
            "https://just-ingredients.fly.dev/.well-known/oauth-protected-resource/v1"
        );
        assert_eq!(
            settings.challenge(Resource::Mcp),
            "Bearer resource_metadata=\"https://just-ingredients.fly.dev/.well-known/oauth-protected-resource/mcp\", scope=\"recipes:read\""
        );
    }
}
