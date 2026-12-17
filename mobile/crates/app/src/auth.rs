//! Signing in with OAuth (`specs/tasks/oauth.md`, plan M4): authorization code with PKCE
//! (S256), through the system browser, back by Universal Link or App Link on
//! `https://{host}/app/callback`. The core makes the URLs and the forms and checks the answer;
//! the random bytes come from the `Random` effect, the browser is the shell's.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use facet::Facet;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::api::Server;

/// The scopes the apps get, whatever they ask (M4): reading, and deleting the account.
pub const SCOPES: &str = "recipes:read account:delete";

pub const CALLBACK_PATH: &str = "/app/callback";

/// Random bytes asked for one sign-in: 32 for the PKCE verifier (43 characters), 16 for `state`.
pub const RANDOM_BYTES: usize = 48;

/// The phone's system, which names the OAuth client.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum Platform {
    Ios,
    Android,
}

impl Platform {
    /// The client id: the URL of its metadata document, on our own host.
    #[must_use]
    pub fn client_id(self, server: &Server) -> String {
        let file = match self {
            Self::Ios => "ios.json",
            Self::Android => "android.json",
        };
        format!("{}/app/{file}", server.issuer())
    }
}

/// The OAuth tokens. Kept in the Keychain or the Keystore (`SecureStore`), never in the cache,
/// the view or the logs.
#[derive(Facet, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Session { .. }")
    }
}

/// One sign-in under way.
#[derive(Clone, PartialEq, Eq)]
pub struct Attempt {
    pub verifier: String,
    pub state: String,
}

impl std::fmt::Debug for Attempt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Attempt { .. }")
    }
}

impl Attempt {
    /// `None` unless `random` has [`RANDOM_BYTES`] bytes.
    #[must_use]
    pub fn from_random(random: &[u8]) -> Option<Self> {
        if random.len() != RANDOM_BYTES {
            return None;
        }
        let (verifier, state) = random.split_at(32);
        Some(Self {
            verifier: URL_SAFE_NO_PAD.encode(verifier),
            state: URL_SAFE_NO_PAD.encode(state),
        })
    }

    fn challenge(&self) -> String {
        URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()))
    }

    /// The page the browser opens.
    pub fn authorize_url(&self, server: &Server, platform: Platform) -> Option<String> {
        let client_id = platform.client_id(server);
        let redirect = redirect_uri(server);
        let resource = resource(server);
        let challenge = self.challenge();
        server
            .url(
                "/oauth/authorize",
                &[
                    ("response_type", "code"),
                    ("client_id", &client_id),
                    ("redirect_uri", &redirect),
                    ("code_challenge", &challenge),
                    ("code_challenge_method", "S256"),
                    ("state", &self.state),
                    ("scope", SCOPES),
                    ("resource", &resource),
                ],
            )
            .map(String::from)
    }

    /// The code of the callback the browser came back with. RFC 9207: `iss` must be our
    /// issuer; `state` must be this attempt's.
    ///
    /// # Errors
    ///
    /// [`Refusal::Denied`] if the person said no, [`Refusal::Invalid`] for anything else.
    pub fn code(&self, callback: &str, server: &Server) -> Result<String, Refusal> {
        let url = crux_http::Url::parse(callback).map_err(|_| Refusal::Invalid)?;
        let expected = redirect_uri(server);
        let mut bare = url.clone();
        bare.set_query(None);
        bare.set_fragment(None);
        if bare.as_str() != expected {
            return Err(Refusal::Invalid);
        }
        let param = |name: &str| {
            url.query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        if param("state").as_deref() != Some(self.state.as_str())
            || param("iss").as_deref() != Some(server.issuer().as_str())
        {
            return Err(Refusal::Invalid);
        }
        if let Some(error) = param("error") {
            return Err(if error == "access_denied" {
                Refusal::Denied
            } else {
                Refusal::Invalid
            });
        }
        param("code")
            .filter(|code| !code.is_empty())
            .ok_or(Refusal::Invalid)
    }

    /// The form that trades `code` for tokens.
    #[must_use]
    pub fn code_form(
        &self,
        code: &str,
        server: &Server,
        platform: Platform,
    ) -> Vec<(String, String)> {
        vec![
            ("grant_type".into(), "authorization_code".into()),
            ("code".into(), code.into()),
            ("redirect_uri".into(), redirect_uri(server)),
            ("client_id".into(), platform.client_id(server)),
            ("code_verifier".into(), self.verifier.clone()),
            ("resource".into(), resource(server)),
        ]
    }
}

/// The form that trades the refresh token for new tokens (rotated by the server).
#[must_use]
pub fn refresh_form(
    session: &Session,
    server: &Server,
    platform: Platform,
) -> Vec<(String, String)> {
    vec![
        ("grant_type".into(), "refresh_token".into()),
        ("refresh_token".into(), session.refresh_token.clone()),
        ("client_id".into(), platform.client_id(server)),
        ("resource".into(), resource(server)),
    ]
}

/// Why a callback was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The person said no on the consent page.
    Denied,
    /// Not our callback, another attempt's, or another issuer's.
    Invalid,
}

#[must_use]
pub fn redirect_uri(server: &Server) -> String {
    format!("{}{CALLBACK_PATH}", server.issuer())
}

fn resource(server: &Server) -> String {
    format!("{}/v1", server.issuer())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> Result<Server, String> {
        Server::parse("https://x.dev").ok_or_else(|| "server".to_string())
    }

    fn attempt() -> Result<Attempt, String> {
        Attempt::from_random(&[7; RANDOM_BYTES]).ok_or_else(|| "attempt".to_string())
    }

    #[test]
    fn the_verifier_and_its_challenge_are_as_rfc_7636_says() -> Result<(), String> {
        // RFC 7636, appendix B
        let attempt = Attempt {
            verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk".into(),
            state: String::new(),
        };
        assert_eq!(
            attempt.challenge(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(self::attempt()?.verifier.len(), 43);
        assert!(Attempt::from_random(&[0; 10]).is_none());
        Ok(())
    }

    #[test]
    fn the_authorize_url_asks_for_v1() -> Result<(), String> {
        let url = attempt()?
            .authorize_url(&server()?, Platform::Ios)
            .ok_or("url")?;
        assert!(url.starts_with("https://x.dev/oauth/authorize?response_type=code"));
        for part in [
            "client_id=https%3A%2F%2Fx.dev%2Fapp%2Fios.json",
            "redirect_uri=https%3A%2F%2Fx.dev%2Fapp%2Fcallback",
            "code_challenge_method=S256",
            "scope=recipes%3Aread+account%3Adelete",
            "resource=https%3A%2F%2Fx.dev%2Fv1",
        ] {
            assert!(url.contains(part), "{part} in {url}");
        }
        Ok(())
    }

    #[test]
    fn a_callback_gives_its_code_only_when_it_is_ours() -> Result<(), String> {
        let (attempt, server) = (attempt()?, server()?);
        let state = attempt.state.clone();
        let ok =
            format!("https://x.dev/app/callback?code=c1&state={state}&iss=https%3A%2F%2Fx.dev");
        assert_eq!(attempt.code(&ok, &server), Ok("c1".to_string()));
        let denied = format!(
            "https://x.dev/app/callback?error=access_denied&state={state}&iss=https%3A%2F%2Fx.dev"
        );
        assert_eq!(attempt.code(&denied, &server), Err(Refusal::Denied));
        for bad in [
            "https://x.dev/app/callback?code=c1&state=other&iss=https%3A%2F%2Fx.dev".to_string(),
            format!("https://x.dev/app/callback?code=c1&state={state}"),
            format!("https://x.dev/app/callback?code=c1&state={state}&iss=https%3A%2F%2Fevil.dev"),
            format!("https://evil.dev/app/callback?code=c1&state={state}&iss=https%3A%2F%2Fx.dev"),
            format!("https://x.dev/app/callback?state={state}&iss=https%3A%2F%2Fx.dev"),
            "pas une url".to_string(),
        ] {
            assert_eq!(attempt.code(&bad, &server), Err(Refusal::Invalid), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn tokens_are_never_printed() {
        let session = Session {
            access_token: "jio_secret".into(),
            refresh_token: "jir_secret".into(),
        };
        assert!(!format!("{session:?}").contains("secret"));
    }
}
