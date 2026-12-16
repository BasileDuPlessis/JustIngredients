//! The HTTP API `/v1` (`specs/tasks/mobile-app.md` §5, M3): the mobile apps' door. The engine's
//! reads as JSON, behind the [`guard`](super::guard) like `/mcp`, its refusals and errors as
//! `application/problem+json`. Another user's recipe is not found (404), never forbidden.
//!
//! The OpenAPI document is made from the handlers and the engine's values ([`ApiDoc`]), served
//! at [`OPENAPI_PATH`] and committed as `contracts/openapi.yaml`, which a test keeps current.

use axum::Router;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use super::guard::{Guard, Limits, guarded};
use super::problem::Problem;
use crate::engine::account::{self, Profile};
use crate::engine::recipes::{self, ListCursor, PAGE_SIZE, PageEntry, RecipeView};
use crate::engine::tokens::{Authenticated, Realm, SCOPE_ACCOUNT_DELETE, SCOPE_RECIPES_READ};
use crate::engine::{EngineError, Lang, Owner};
use crate::unit_view::UnitView;

/// The door's path: the protected resource of the mobile apps' tokens.
pub const PATH: &str = "/v1";

/// Where the OpenAPI document is served, without a token.
pub const OPENAPI_PATH: &str = "/v1/openapi.json";

#[derive(Debug, Clone)]
struct Api {
    pool: PgPool,
}

/// The `/v1` routes behind their guard (personal keys, and the apps' OAuth access tokens when
/// the authorization server runs), and the OpenAPI document.
pub fn router(
    pool: PgPool,
    realm: Realm,
    limits: Limits,
    oauth: Option<&super::oauth::OAuthSettings>,
) -> Router {
    let guard = Guard::with_problems(
        pool.clone(),
        realm,
        "v1",
        SCOPE_RECIPES_READ,
        limits,
        oauth.map(|settings| (settings, super::oauth::Resource::Api)),
    );
    let routes = Router::new()
        .route("/v1/me", get(me).delete(delete_me))
        .route("/v1/recipes", get(list))
        .route("/v1/recipes/{id}", get(recipe))
        .with_state(Api { pool });
    // Added after the guard's layer: the document is public
    guarded(routes, guard).route(OPENAPI_PATH, get(openapi_json))
}

/// The `/v1` contract.
#[derive(utoipa::OpenApi)]
#[openapi(
    info(
        title = "JustIngredients API",
        version = "1",
        description = "Read the recipes saved with the JustIngredients Telegram bot, and delete \
            the account. A personal key (`/cle` in the bot) or, for the mobile apps, an OAuth \
            access token, as `Authorization: Bearer`. Errors are `application/problem+json` \
            (RFC 9457) with a stable `code`."
    ),
    servers((url = "https://just-ingredients.fly.dev")),
    paths(me, delete_me, list, recipe),
    components(schemas(
        Profile,
        Lang,
        RecipeList,
        PageEntry,
        RecipeView,
        recipes::RecipeEntry,
        recipes::ShownIngredient,
        recipes::StoredMeasure,
        recipes::Shown,
        recipes::ScaleShown,
        Problem
    )),
    modifiers(&BearerAuth),
    security(("bearer" = []))
)]
pub struct ApiDoc;

struct BearerAuth;

impl utoipa::Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .description(Some(
                        "A personal key (`ji_…`) or an OAuth access token. Reading needs the \
                         scope `recipes:read`; deleting the account, `account:delete`.",
                    ))
                    .build(),
            ),
        );
    }
}

/// The document as `contracts/openapi.yaml` keeps it.
pub fn openapi_yaml() -> anyhow::Result<String> {
    use utoipa::OpenApi as _;
    ApiDoc::openapi()
        .to_yaml()
        .map_err(|error| anyhow::anyhow!("Could not write the OpenAPI document: {error}"))
}

async fn openapi_json() -> Response {
    use utoipa::OpenApi as _;
    match ApiDoc::openapi().to_json() {
        Ok(json) => (
            [(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            )],
            json,
        )
            .into_response(),
        Err(_) => Problem::internal().into_response(),
    }
}

/// The owner's language and unit view.
#[utoipa::path(
    get,
    path = "/v1/me",
    tag = "account",
    responses(
        (status = 200, description = "The owner's settings, as the bot keeps them.", body = Profile),
        (status = 401, description = "No valid token.", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn me(
    State(api): State<Api>,
    Extension(authenticated): Extension<Authenticated>,
    headers: HeaderMap,
) -> Response {
    match account::profile(&api.pool, authenticated.owner).await {
        Ok(profile) => tagged(&headers, &profile),
        Err(error) => failure(&error),
    }
}

/// Deletes the account and everything kept for it: recipes, keys, connected apps. Cannot be
/// undone. Writing to the bot again starts a new account.
#[utoipa::path(
    delete,
    path = "/v1/me",
    tag = "account",
    responses(
        (status = 204, description = "Deleted (or nothing was left to delete)."),
        (status = 401, description = "No valid token.", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "The token does not allow `account:delete`.", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn delete_me(
    State(api): State<Api>,
    Extension(authenticated): Extension<Authenticated>,
) -> Response {
    if !authenticated.allows(SCOPE_ACCOUNT_DELETE) {
        let mut response = Problem::new(
            StatusCode::FORBIDDEN,
            "insufficient_scope",
            "Deleting the account needs the scope account:delete (the mobile apps).",
        )
        .into_response();
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            HeaderValue::from_static(
                "Bearer error=\"insufficient_scope\", scope=\"account:delete\"",
            ),
        );
        return response;
    }
    match account::delete(&api.pool, authenticated.owner).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => failure(&error),
    }
}

/// `GET /v1/recipes`: a page of the list, or what a search finds.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
struct ListQuery {
    /// `next_cursor` of the previous page; none for the first.
    cursor: Option<String>,
    /// Words to search for, as the bot's search: one page of results, best first, no cursor.
    q: Option<String>,
}

/// A page of the owner's recipes.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct RecipeList {
    pub recipes: Vec<PageEntry>,
    /// The cursor of the next page; `null` on the last one.
    pub next_cursor: Option<String>,
}

/// The owner's named recipes, in the bot's order (case and accents ignored, numbers by value),
/// 100 a page; with `q`, those a search finds.
#[utoipa::path(
    get,
    path = "/v1/recipes",
    tag = "recipes",
    params(ListQuery),
    responses(
        (status = 200, description = "A page of recipes.", body = RecipeList),
        (status = 304, description = "Unchanged since the `ETag` given in `If-None-Match`."),
        (status = 400, description = "A cursor the server did not give.", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid token.", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn list(
    State(api): State<Api>,
    Extension(authenticated): Extension<Authenticated>,
    headers: HeaderMap,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Response {
    let Ok(Query(query)) = query else {
        return Problem::invalid("Query not understood: cursor and q are texts.").into_response();
    };
    let owner = authenticated.owner;
    let found = match query.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        Some(words) => recipes::search_page(&api.pool, owner, words)
            .await
            .map(|recipes| RecipeList {
                recipes,
                next_cursor: None,
            }),
        None => {
            let after = match query.cursor.as_deref() {
                None | Some("") => None,
                Some(text) => match ListCursor::decode(text) {
                    Some(cursor) => Some(cursor),
                    None => {
                        return Problem::invalid("This cursor was not given by the server.")
                            .into_response();
                    }
                },
            };
            recipes::page(&api.pool, owner, after.as_ref(), PAGE_SIZE)
                .await
                .map(|page| RecipeList {
                    recipes: page.recipes,
                    next_cursor: page.next.map(|next| next.encode()),
                })
        }
    };
    match found {
        Ok(list) => tagged(&headers, &list),
        Err(error) => failure(&error),
    }
}

/// `GET /v1/recipes/{id}`: how to show it.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
struct RecipeQuery {
    /// `recipe`, `weight`, `french` or `us`; the owner's own view when not given.
    units: Option<String>,
    /// `fr` or `en`: unit names and decimal separator; the owner's language when not given.
    lang: Option<String>,
    /// A factor (`2`, `0.5`, `2/3`, `150 %`), an ingredient's new quantity (`4 oeufs`), dishes
    /// (`20x30 → 30x40`) or servings (`de 4 à 6 personnes`).
    scale: Option<String>,
}

/// One recipe of the owner, its measures in a unit view, maybe scaled.
#[utoipa::path(
    get,
    path = "/v1/recipes/{id}",
    tag = "recipes",
    params(("id" = i64, Path, description = "The recipe's id."), RecipeQuery),
    responses(
        (status = 200, description = "The recipe as a card shows it.", body = RecipeView),
        (status = 304, description = "Unchanged since the `ETag` given in `If-None-Match`."),
        (status = 400, description = "A unit view, language or scale refused.", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid token.", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such recipe of the owner's.", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn recipe(
    State(api): State<Api>,
    Extension(authenticated): Extension<Authenticated>,
    headers: HeaderMap,
    id: Result<Path<String>, PathRejection>,
    query: Result<Query<RecipeQuery>, QueryRejection>,
) -> Response {
    let Some(id) = id.ok().and_then(|Path(id)| id.parse::<i64>().ok()) else {
        return Problem::not_found().into_response();
    };
    let Ok(Query(query)) = query else {
        return Problem::invalid("Query not understood: units, lang and scale are texts.")
            .into_response();
    };
    let view = match query.units.as_deref().map(UnitView::parse) {
        None => None,
        Some(Some(view)) => Some(view),
        Some(None) => {
            return Problem::invalid("units must be one of recipe, weight, french, us.")
                .into_response();
        }
    };
    let asked_lang = match query.lang.as_deref() {
        None => None,
        Some("fr") => Some(Lang::Fr),
        Some("en") => Some(Lang::En),
        Some(_) => return Problem::invalid("lang must be fr or en.").into_response(),
    };
    let owner = authenticated.owner;
    match read_recipe(
        &api.pool,
        owner,
        id,
        view,
        asked_lang,
        query.scale.as_deref(),
    )
    .await
    {
        Ok(recipe) => tagged(&headers, &recipe),
        Err(error) => failure(&error),
    }
}

async fn read_recipe(
    pool: &PgPool,
    owner: Owner,
    id: i64,
    view: Option<UnitView>,
    asked_lang: Option<Lang>,
    scale: Option<&str>,
) -> Result<RecipeView, EngineError> {
    let lang = match asked_lang {
        Some(lang) => lang,
        // As the MCP door: a recipe is still shown when the language cannot be read
        None => crate::engine::language_of(pool, owner)
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(error = %error, "Could not read the user's language");
                Lang::default()
            }),
    };
    let scale = match scale.map(str::trim).filter(|scale| !scale.is_empty()) {
        Some(asked) => Some(recipes::scale_of(pool, owner, id, asked).await?),
        None => None,
    };
    recipes::scaled_recipe(pool, owner, id, view, lang, scale.as_ref()).await
}

/// `value` as JSON with its `ETag` (a digest of the body), or `304` when the client has it.
fn tagged<T: Serialize>(headers: &HeaderMap, value: &T) -> Response {
    let Ok(body) = serde_json::to_vec(value) else {
        return Problem::internal().into_response();
    };
    let tag = entity_tag(&body);
    let cache = [
        (header::ETAG, tag.clone()),
        (
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-cache"),
        ),
    ];
    if has_tag(headers, &tag) {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    (
        cache,
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        )],
        body,
    )
        .into_response()
}

/// A strong entity tag: the first 16 bytes of the body's SHA-256, in hexadecimal and quotes.
fn entity_tag(body: &[u8]) -> HeaderValue {
    let digest = Sha256::digest(body);
    let hex: String = digest
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    HeaderValue::from_str(&format!("\"{hex}\"")).unwrap_or(HeaderValue::from_static("\"\""))
}

/// Whether `If-None-Match` names `tag` (weakly, as RFC 9110 compares for it) or is `*`.
fn has_tag(headers: &HeaderMap, tag: &HeaderValue) -> bool {
    let Ok(tag) = tag.to_str() else {
        return false;
    };
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|given| given == "*" || given.strip_prefix("W/").unwrap_or(given) == tag)
}

/// An engine error as the client is told it.
fn failure(error: &EngineError) -> Response {
    match error {
        EngineError::NotFound => Problem::not_found(),
        EngineError::Scale(reason) => Problem::new(
            StatusCode::BAD_REQUEST,
            "scale_refused",
            super::mcp::scale_refused(reason),
        ),
        EngineError::Invalid(reason) => Problem::invalid(format!("Refused: {reason}.")),
        EngineError::InvalidLine { .. } | EngineError::TooMany { .. } => {
            Problem::invalid(error.to_string())
        }
        EngineError::LimitReached | EngineError::Internal(_) => {
            tracing::warn!(error = %error, door = "v1", "A /v1 request failed");
            Problem::internal()
        }
    }
    .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(header::IF_NONE_MATCH, value);
        }
        headers
    }

    #[test]
    fn a_tag_is_matched_as_rfc_9110_says() {
        let tag = entity_tag(b"{}");
        let text = tag.to_str().unwrap_or_default().to_string();
        assert_eq!(text.len(), 34, "32 hex digits in quotes: {text}");
        assert!(has_tag(&asking(&text), &tag));
        assert!(
            has_tag(&asking(&format!("W/{text}")), &tag),
            "weak comparison"
        );
        assert!(has_tag(&asking(&format!("\"other\", {text}")), &tag));
        assert!(has_tag(&asking("*"), &tag));
        assert!(!has_tag(&asking("\"other\""), &tag));
        assert!(!has_tag(&HeaderMap::new(), &tag));
    }

    #[test]
    fn the_body_changes_the_tag() {
        assert_ne!(entity_tag(b"{\"a\":1}"), entity_tag(b"{\"a\":2}"));
        assert_eq!(entity_tag(b"{\"a\":1}"), entity_tag(b"{\"a\":1}"));
    }
}
