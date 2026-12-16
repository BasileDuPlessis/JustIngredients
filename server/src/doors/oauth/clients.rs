//! The clients allowed to sign users in (`specs/tasks/oauth.md`, §7, and
//! `specs/tasks/mobile-app.md`, M4): known clients only, each with its exact redirect URIs, its
//! resource and its scopes, pinned here rather than fetched from its Client ID Metadata Document
//! (no request forgery, no cache, nothing a client's server could change).
//!
//! - The assistants (claude.ai, ChatGPT) reach `/mcp`, reading and, if the user ticks it,
//!   writing.
//! - The mobile apps reach `/v1`, reading and deleting the account; their ids and their one
//!   redirect URI are on our own host (`/app/ios.json`, `/app/callback`), so the list is made
//!   for a host. Their metadata documents are served by [`super::app`].
//!
//! All are public clients: they authenticate at the token endpoint with PKCE alone
//! (`token_endpoint_auth_method` `none`; ChatGPT's document names `private_key_jwt` first and
//! lists `none` too). Claude Code is not here: it uses the personal keys of `/cle`.

use crate::engine::tokens::{SCOPE_ACCOUNT_DELETE, SCOPE_RECIPES_READ, SCOPE_RECIPES_WRITE};

/// A protected resource of ours: a door OAuth access tokens are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    /// The MCP door, for the assistants.
    Mcp,
    /// The HTTP API, for the mobile apps.
    Api,
}

impl Resource {
    /// Its path on our origin.
    pub fn path(self) -> &'static str {
        match self {
            Self::Mcp => crate::doors::mcp::PATH,
            Self::Api => crate::doors::api::PATH,
        }
    }
}

/// One of the mobile apps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    Ios,
    Android,
}

impl App {
    /// Both apps.
    pub const ALL: [Self; 2] = [Self::Ios, Self::Android];

    /// The path of its Client ID Metadata Document, which is also its client id on our origin.
    pub fn metadata_path(self) -> &'static str {
        match self {
            Self::Ios => "/app/ios.json",
            Self::Android => "/app/android.json",
        }
    }

    /// The app of a client id (`https://{host}/app/ios.json`), whatever the host: grants are only
    /// ever made for allowed clients, so the path tells which app holds one.
    pub fn of_client_id(client_id: &str) -> Option<Self> {
        let url = reqwest::Url::parse(client_id).ok()?;
        if url.scheme() != "https" || url.query().is_some() {
            return None;
        }
        Self::ALL
            .into_iter()
            .find(|app| url.path() == app.metadata_path())
    }
}

/// Where both apps are sent back: a Universal Link and an App Link (`super::app`), no custom
/// scheme.
pub const APP_CALLBACK_PATH: &str = "/app/callback";

/// Who a client is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An assistant (claude.ai, ChatGPT), on `/mcp`.
    Assistant,
    /// One of our mobile apps, on `/v1`.
    App(App),
}

/// A client allowed to sign users in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    /// Its client id: the URL of its metadata document, compared exactly.
    pub id: String,
    /// The name the consent page shows: the host of its client id, not a self-declared name.
    pub name: &'static str,
    /// Where it may be sent back, compared exactly.
    pub redirect_uris: Vec<String>,
    /// The one resource its tokens are for.
    pub resource: Resource,
    pub kind: Kind,
}

/// The assistants: their client id, name and redirect URI.
const ASSISTANTS: &[(&str, &str, &str)] = &[
    (
        "https://claude.ai/oauth/mcp-oauth-client-metadata",
        "claude.ai",
        "https://claude.ai/api/mcp/auth_callback",
    ),
    (
        "https://chatgpt.com/oauth/client.json",
        "chatgpt.com",
        "https://chatgpt.com/connector_platform_oauth_redirect",
    ),
];

/// The allowed clients of the authorization server whose issuer is `issuer`
/// (`https://just-ingredients.fly.dev`).
pub fn for_issuer(issuer: &str) -> Vec<Client> {
    let assistants = ASSISTANTS.iter().map(|(id, name, redirect)| Client {
        id: (*id).to_string(),
        name,
        redirect_uris: vec![(*redirect).to_string()],
        resource: Resource::Mcp,
        kind: Kind::Assistant,
    });
    let apps = App::ALL.into_iter().map(|app| Client {
        id: format!("{issuer}{}", app.metadata_path()),
        name: match app {
            App::Ios => "JustIngredients iPhone",
            App::Android => "JustIngredients Android",
        },
        redirect_uris: vec![format!("{issuer}{APP_CALLBACK_PATH}")],
        resource: Resource::Api,
        kind: Kind::App(app),
    });
    assistants.chain(apps).collect()
}

/// The name of an assistant's client id, without a host: for the bot, which lists grants.
pub fn assistant_name(client_id: &str) -> Option<&'static str> {
    ASSISTANTS
        .iter()
        .find(|(id, _, _)| *id == client_id)
        .map(|(_, name, _)| *name)
}

impl Client {
    /// Whether `redirect_uri` is one of the client's, exactly.
    pub fn allows_redirect(&self, redirect_uri: &str) -> bool {
        self.redirect_uris
            .iter()
            .any(|allowed| allowed == redirect_uri)
    }

    /// The scopes its sign-in asks for, from `asked` (space separated):
    /// - an assistant: reading, and writing if asked (the user still ticks it on the consent
    ///   page);
    /// - an app: reading and deleting the account, whatever it asks (Apple requires the app to
    ///   delete the account; `engine::oauth::decide` never adds writing to such a request).
    pub fn scopes(&self, asked: Option<&str>) -> Vec<String> {
        let mut scopes = vec![SCOPE_RECIPES_READ.to_string()];
        match self.kind {
            Kind::Assistant => {
                if asked
                    .is_some_and(|asked| asked.split(' ').any(|scope| scope == SCOPE_RECIPES_WRITE))
                {
                    scopes.push(SCOPE_RECIPES_WRITE.to_string());
                }
            }
            Kind::App(_) => scopes.push(SCOPE_ACCOUNT_DELETE.to_string()),
        }
        scopes
    }

    /// The origin of a redirect URI (`https://claude.ai`), for the consent page's
    /// `form-action`: the browser follows our 303 to it after the form is posted.
    pub fn redirect_origin(redirect_uri: &str) -> Option<String> {
        let url = reqwest::Url::parse(redirect_uri).ok()?;
        (url.scheme() == "https").then(|| url.origin().ascii_serialization())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ISSUER: &str = "https://just-ingredients.fly.dev";

    fn find(id: &str) -> Option<Client> {
        for_issuer(ISSUER)
            .into_iter()
            .find(|client| client.id == id)
    }

    #[test]
    fn only_known_clients_and_their_exact_redirects() {
        let claude = find("https://claude.ai/oauth/mcp-oauth-client-metadata");
        assert_eq!(claude.as_ref().map(|client| client.name), Some("claude.ai"));
        assert!(claude.as_ref().is_some_and(|client| {
            client.allows_redirect("https://claude.ai/api/mcp/auth_callback")
        }));
        for other in [
            "https://claude.ai/api/mcp/auth_callback/",
            "https://claude.ai/api/mcp/auth_callback?x=1",
            "https://evil.example/api/mcp/auth_callback",
            "http://claude.ai/api/mcp/auth_callback",
        ] {
            assert!(
                !claude
                    .as_ref()
                    .is_some_and(|client| client.allows_redirect(other)),
                "{other}"
            );
        }
        assert!(
            find("https://claude.ai/oauth/claude-code-client-metadata").is_none(),
            "Claude Code uses /cle keys"
        );
        assert!(find("https://chatgpt.com/oauth/client.json/").is_none());
        assert!(find("https://evil.example/client.json").is_none());
        assert!(find("https://evil.example/app/ios.json").is_none());
    }

    #[test]
    fn the_apps_are_on_our_host_for_the_api() {
        let ios = find("https://just-ingredients.fly.dev/app/ios.json");
        assert_eq!(
            ios.as_ref().map(|client| client.kind),
            Some(Kind::App(App::Ios))
        );
        assert_eq!(
            ios.as_ref().map(|client| client.resource),
            Some(Resource::Api)
        );
        assert!(ios.as_ref().is_some_and(|client| {
            client.allows_redirect("https://just-ingredients.fly.dev/app/callback")
        }));
        let android = find("https://just-ingredients.fly.dev/app/android.json");
        assert_eq!(
            android.as_ref().map(|client| client.kind),
            Some(Kind::App(App::Android))
        );
        assert!(
            !for_issuer("https://just-ingredients-staging.fly.dev")
                .iter()
                .any(|client| client.id.starts_with(ISSUER)),
            "staging has its own app ids"
        );
    }

    #[test]
    fn each_kind_gets_only_its_scopes() {
        let clients = for_issuer(ISSUER);
        let everything = Some("recipes:read recipes:write account:delete admin");
        for client in &clients {
            let scopes = client.scopes(everything);
            match client.kind {
                Kind::Assistant => assert_eq!(scopes, [SCOPE_RECIPES_READ, SCOPE_RECIPES_WRITE]),
                Kind::App(_) => assert_eq!(scopes, [SCOPE_RECIPES_READ, SCOPE_ACCOUNT_DELETE]),
            }
            let least = match client.kind {
                Kind::Assistant => vec![SCOPE_RECIPES_READ],
                Kind::App(_) => vec![SCOPE_RECIPES_READ, SCOPE_ACCOUNT_DELETE],
            };
            assert_eq!(client.scopes(None), least);
            assert_eq!(client.scopes(Some("admin")), least);
        }
    }

    #[test]
    fn the_app_of_a_client_id_is_read_from_its_path() {
        assert_eq!(
            App::of_client_id("https://just-ingredients-staging.fly.dev/app/android.json"),
            Some(App::Android)
        );
        assert_eq!(
            App::of_client_id("https://claude.ai/oauth/client.json"),
            None
        );
        assert_eq!(App::of_client_id("http://x.example/app/ios.json"), None);
        assert_eq!(
            App::of_client_id("https://x.example/app/ios.json?a=1"),
            None
        );
        assert_eq!(
            assistant_name("https://chatgpt.com/oauth/client.json"),
            Some("chatgpt.com")
        );
        assert_eq!(assistant_name("https://x.example/app/ios.json"), None);
    }

    #[test]
    fn every_redirect_is_https_with_an_origin() {
        for client in for_issuer(ISSUER) {
            assert!(client.id.starts_with("https://"));
            for redirect in &client.redirect_uris {
                assert!(Client::redirect_origin(redirect).is_some(), "{redirect}");
            }
        }
        assert_eq!(
            Client::redirect_origin("https://chatgpt.com/connector_platform_oauth_redirect")
                .as_deref(),
            Some("https://chatgpt.com")
        );
        assert_eq!(Client::redirect_origin("http://localhost:3000/cb"), None);
    }
}
