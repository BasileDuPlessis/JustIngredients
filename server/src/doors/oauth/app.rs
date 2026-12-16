//! What the mobile apps' sign-in needs on our origin (`specs/tasks/mobile-app.md`, M4):
//!
//! - their Client ID Metadata Documents (`/app/ios.json`, `/app/android.json`): what
//!   [`super::clients`] pins, published for anyone to read;
//! - the files that let the apps open their return address `https://{host}/app/callback`:
//!   `/.well-known/apple-app-site-association` (a Universal Link, and the `webcredentials` an
//!   `ASWebAuthenticationSession` with an `https` callback needs) and
//!   `/.well-known/assetlinks.json` (an App Link). Without the apps' identities
//!   ([`AppLinksConfig`]), they answer 404;
//! - `/app/callback` itself, which only a browser without the app reaches: a page saying to go
//!   back to the app. The code in its address is useless without the app's PKCE verifier, and is
//!   neither logged nor sent anywhere (no referrer, never cached).

use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::json;

use super::OAuthSettings;
use super::clients::{APP_CALLBACK_PATH, App};
use super::page::{lang_of, text};
use crate::config::AppLinksConfig;
use crate::engine::tokens::{SCOPE_ACCOUNT_DELETE, SCOPE_RECIPES_READ};

/// Where the Universal Links file is served (no extension, no redirect: Apple's rules).
pub const APPLE_ASSOCIATION_PATH: &str = "/.well-known/apple-app-site-association";

/// Where the App Links file is served.
pub const ASSET_LINKS_PATH: &str = "/.well-known/assetlinks.json";

#[derive(Debug)]
struct AppPages {
    settings: OAuthSettings,
    links: AppLinksConfig,
}

/// The apps' routes.
pub fn router(settings: OAuthSettings, links: AppLinksConfig) -> Router {
    let mut router = Router::new();
    for app in App::ALL {
        router = router.route(
            app.metadata_path(),
            get(move |pages| async move { client_metadata(pages, app) }),
        );
    }
    router
        .route(APP_CALLBACK_PATH, get(callback))
        .route(APPLE_ASSOCIATION_PATH, get(apple_association))
        .route(ASSET_LINKS_PATH, get(asset_links))
        .with_state(Arc::new(AppPages { settings, links }))
}

/// An app's Client ID Metadata Document: its id is the document's own URL.
pub fn client_metadata_document(settings: &OAuthSettings, app: App) -> serde_json::Value {
    let id = format!("{}{}", settings.issuer, app.metadata_path());
    let client = settings.client(&id);
    json!({
        "client_id": id,
        "client_name": client.map(|client| client.name),
        "client_uri": settings.issuer,
        "redirect_uris": client.map(|client| client.redirect_uris.clone()),
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
        "scope": format!("{SCOPE_RECIPES_READ} {SCOPE_ACCOUNT_DELETE}"),
    })
}

/// The Universal Links file: the iOS apps open `/app/callback` and may use our origin's
/// credentials; `None` without an iOS app.
pub fn apple_association_document(links: &AppLinksConfig) -> Option<serde_json::Value> {
    (!links.apple_app_ids.is_empty()).then(|| {
        json!({
            "applinks": {
                "details": [{
                    "appIDs": links.apple_app_ids,
                    "components": [{ "/": APP_CALLBACK_PATH, "comment": "OAuth sign-in" }],
                }],
            },
            "webcredentials": { "apps": links.apple_app_ids },
        })
    })
}

/// The App Links file: the Android app, by its package and signing certificates, handles our
/// links (its manifest names `/app/callback` only); `None` without an Android app.
pub fn asset_links_document(links: &AppLinksConfig) -> Option<serde_json::Value> {
    links.android_package.as_ref().map(|package| {
        json!([{
            "relation": ["delegate_permission/common.handle_all_urls"],
            "target": {
                "namespace": "android_app",
                "package_name": package,
                "sha256_cert_fingerprints": links.android_cert_sha256,
            },
        }])
    })
}

fn client_metadata(State(pages): State<Arc<AppPages>>, app: App) -> Response {
    json_document(Some(client_metadata_document(&pages.settings, app)))
}

async fn apple_association(State(pages): State<Arc<AppPages>>) -> Response {
    json_document(apple_association_document(&pages.links))
}

async fn asset_links(State(pages): State<Arc<AppPages>>) -> Response {
    json_document(asset_links_document(&pages.links))
}

/// The page of a browser that reached the return address without the app.
async fn callback(headers: axum::http::HeaderMap) -> Response {
    let lang = lang_of(&headers);
    super::page::html_in(
        lang,
        StatusCode::OK,
        text(lang, "Retournez dans l'app", "Go back to the app"),
        text(
            lang,
            "<p>Cette page sert à la connexion de l'app JustIngredients. Ouvrez l'app sur ce \
             téléphone pour terminer, ou recommencez la connexion depuis l'app.</p>",
            "<p>This page is for signing in to the JustIngredients app. Open the app on this \
             phone to finish, or start signing in again from the app.</p>",
        ),
    )
}

/// A public JSON document, or 404 when there is none.
fn json_document(value: Option<serde_json::Value>) -> Response {
    let cache = (
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    match value {
        Some(value) => (
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json"),
                ),
                cache,
            ],
            value.to_string(),
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, [cache], "Not found").into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_apps_document_is_the_pinned_client() {
        let settings = OAuthSettings::for_host("just-ingredients.fly.dev");
        let ios = client_metadata_document(&settings, App::Ios);
        assert_eq!(
            ios["client_id"],
            "https://just-ingredients.fly.dev/app/ios.json"
        );
        assert!(
            settings
                .client("https://just-ingredients.fly.dev/app/ios.json")
                .is_some_and(|client| ios["redirect_uris"] == json!(client.redirect_uris)),
            "{ios}"
        );
        assert_eq!(
            ios["redirect_uris"],
            json!(["https://just-ingredients.fly.dev/app/callback"])
        );
        assert_eq!(ios["token_endpoint_auth_method"], "none");
        let android = client_metadata_document(&settings, App::Android);
        assert_eq!(android["client_name"], "JustIngredients Android");
    }

    #[test]
    fn the_link_files_name_the_configured_apps_only() {
        assert!(apple_association_document(&AppLinksConfig::default()).is_none());
        assert!(asset_links_document(&AppLinksConfig::default()).is_none());
        let links = AppLinksConfig {
            apple_app_ids: vec!["ABCDE12345.com.justingredients.app".to_string()],
            android_package: Some("com.justingredients.app".to_string()),
            android_cert_sha256: vec!["AB:CD".to_string()],
        };
        let apple = apple_association_document(&links);
        assert_eq!(
            apple
                .as_ref()
                .map(|doc| doc["applinks"]["details"][0]["components"][0]["/"].clone()),
            Some(json!("/app/callback"))
        );
        assert_eq!(
            apple.map(|doc| doc["webcredentials"]["apps"].clone()),
            Some(json!(["ABCDE12345.com.justingredients.app"]))
        );
        let android = asset_links_document(&links);
        assert_eq!(
            android.map(|doc| doc[0]["target"]["package_name"].clone()),
            Some(json!("com.justingredients.app"))
        );
    }
}
