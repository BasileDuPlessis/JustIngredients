//! The `/v1` door over HTTP on a real database (`specs/tasks/mobile-app.md`, M3): two users
//! everywhere, errors as `application/problem+json`.
//!
//! They need Postgres: `cargo test --test api_tests -- --include-ignored` with `DATABASE_URL`
//! set to a throwaway database.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use just_ingredients::db::{
    NewIngredient, get_or_create_user, init_database_schema, save_recipe, update_recipe_name,
};
use just_ingredients::doors::guard::Limits;
use just_ingredients::engine::Owner;
use just_ingredients::engine::tokens::{self, Access, Realm};
use serde_json::Value;
use sqlx::PgPool;

const ALICE: i64 = 501;
const BOB: i64 = 502;

async fn serve(pool: &PgPool) -> Result<SocketAddr> {
    let app = just_ingredients::doors::api::router(
        pool.clone(),
        Realm::Production,
        Limits::default(),
        None,
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    Ok(address)
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder().no_proxy().build()?)
}

/// A request's status, headers and body as JSON (`Null` when empty).
struct Answer {
    status: u16,
    headers: reqwest::header::HeaderMap,
    body: Value,
}

async fn send(request: reqwest::RequestBuilder) -> Result<Answer> {
    let response = request.send().await?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let text = response.text().await?;
    let body = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).with_context(|| format!("not JSON: {text}"))?
    };
    Ok(Answer {
        status,
        headers,
        body,
    })
}

async fn get(address: SocketAddr, path: &str, secret: Option<&str>) -> Result<Answer> {
    let mut request = client()?.get(format!("http://{address}{path}"));
    if let Some(secret) = secret {
        request = request.bearer_auth(secret);
    }
    send(request).await
}

fn is_problem(answer: &Answer, status: u16, code: &str) -> bool {
    answer.status == status
        && answer.body["code"] == code
        && answer.body["status"] == status
        && answer
            .headers
            .get("content-type")
            .is_some_and(|value| value == "application/problem+json")
}

/// Alice: "Tarte aux poireaux" and "crêpes", French; Bob: a soup. Their keys and the tart's id.
async fn two_users(pool: &PgPool) -> Result<(String, String, i64, i64)> {
    init_database_schema(pool).await?;
    let tart = save_recipe(
        pool,
        ALICE,
        Some("fr"),
        "",
        "Tarte aux poireaux",
        &[NewIngredient {
            name: "farine",
            quantity: Some(2.0),
            unit: Some("cup"),
        }],
    )
    .await?
    .recipe_id;
    save_recipe(pool, ALICE, Some("fr"), "", "crêpes", &[]).await?;
    let soup = save_recipe(pool, BOB, Some("en"), "", "Soup", &[])
        .await?
        .recipe_id;
    let alice = tokens::create(pool, Owner::telegram(ALICE), Realm::Production).await?;
    let bob = tokens::create(pool, Owner::telegram(BOB), Realm::Production).await?;
    Ok((alice.secret, bob.secret, tart, soup))
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn the_owner_reads_their_settings_list_and_recipes(pool: PgPool) -> Result<()> {
    let (alice, _, tart, _) = two_users(&pool).await?;
    let address = serve(&pool).await?;

    let me = get(address, "/v1/me", Some(&alice)).await?;
    assert_eq!(me.status, 200);
    assert_eq!(
        me.body,
        serde_json::json!({"lang": "fr", "unit_view": "french"})
    );

    let list = get(address, "/v1/recipes", Some(&alice)).await?;
    assert_eq!(list.status, 200);
    let names: Vec<&str> = list.body["recipes"]
        .as_array()
        .context("recipes")?
        .iter()
        .filter_map(|recipe| recipe["name"].as_str())
        .collect();
    assert_eq!(names, ["crêpes", "Tarte aux poireaux"], "not Bob's");
    assert_eq!(list.body["next_cursor"], Value::Null);
    assert!(list.body["recipes"][0]["updated_at"].is_string());

    let found = get(address, "/v1/recipes?q=poireaux", Some(&alice)).await?;
    assert_eq!(found.body["recipes"][0]["id"], tart);

    let card = get(
        address,
        &format!("/v1/recipes/{tart}?units=weight&lang=en&scale=2"),
        Some(&alice),
    )
    .await?;
    assert_eq!(card.status, 200, "{}", card.body);
    assert_eq!(card.body["unit_view"], "weight");
    assert_eq!(card.body["ingredients"][0]["stored"]["quantity"], 2.0);
    assert_eq!(card.body["ingredients"][0]["shown"]["text"], "480 g");
    assert!(card.body["scale"]["factor"] == 2.0);
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn refusals_are_problems_and_others_recipes_are_not_found(pool: PgPool) -> Result<()> {
    let (alice, _, tart, soup) = two_users(&pool).await?;
    let address = serve(&pool).await?;

    let none = get(address, "/v1/me", None).await?;
    assert!(is_problem(&none, 401, "unauthorized"), "{}", none.body);
    assert!(none.headers.contains_key("www-authenticate"));
    let wrong = get(address, "/v1/me", Some("ji_nottherightkey")).await?;
    assert!(is_problem(&wrong, 401, "unauthorized"));

    for path in [
        format!("/v1/recipes/{soup}"),
        "/v1/recipes/999999".to_string(),
        "/v1/recipes/abc".to_string(),
    ] {
        let answer = get(address, &path, Some(&alice)).await?;
        assert!(
            is_problem(&answer, 404, "not_found"),
            "{path}: {}",
            answer.body
        );
    }
    for (path, code) in [
        (
            format!("/v1/recipes/{tart}?units=metric"),
            "invalid_request",
        ),
        (format!("/v1/recipes/{tart}?lang=de"), "invalid_request"),
        (
            format!("/v1/recipes/{tart}?scale=beaucoup"),
            "scale_refused",
        ),
        ("/v1/recipes?cursor=forged".to_string(), "invalid_request"),
    ] {
        let answer = get(address, &path, Some(&alice)).await?;
        assert!(is_problem(&answer, 400, code), "{path}: {}", answer.body);
    }
    // The scale of another user's recipe tells nothing of it
    let answer = get(
        address,
        &format!("/v1/recipes/{soup}?scale=2"),
        Some(&alice),
    )
    .await?;
    assert!(is_problem(&answer, 404, "not_found"));
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn pages_follow_each_other_to_the_end(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    for n in 0..230 {
        save_recipe(&pool, ALICE, Some("fr"), "", &format!("Recette {n}"), &[]).await?;
    }
    let alice = tokens::create(&pool, Owner::telegram(ALICE), Realm::Production).await?;
    let address = serve(&pool).await?;
    let mut seen = Vec::new();
    let mut path = "/v1/recipes".to_string();
    loop {
        let page = get(address, &path, Some(&alice.secret)).await?;
        assert_eq!(page.status, 200);
        let recipes = page.body["recipes"].as_array().context("recipes")?;
        assert!(recipes.len() <= 100);
        seen.extend(
            recipes
                .iter()
                .filter_map(|recipe| recipe["name"].as_str().map(str::to_string)),
        );
        match page.body["next_cursor"].as_str() {
            Some(cursor) => path = format!("/v1/recipes?cursor={cursor}"),
            None => break,
        }
    }
    let expected: Vec<String> = (0..230).map(|n| format!("Recette {n}")).collect();
    assert_eq!(seen, expected, "numbers by value, each once");
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn an_unchanged_recipe_answers_304_and_a_change_a_new_tag(pool: PgPool) -> Result<()> {
    let (alice, _, tart, _) = two_users(&pool).await?;
    let address = serve(&pool).await?;
    let path = format!("http://{address}/v1/recipes/{tart}");
    let first = send(client()?.get(&path).bearer_auth(&alice)).await?;
    let tag = first.headers.get("etag").context("an ETag")?.clone();
    assert_eq!(
        first
            .headers
            .get("cache-control")
            .map(|value| value.as_bytes()),
        Some(&b"private, no-cache"[..])
    );

    let again = send(
        client()?
            .get(&path)
            .bearer_auth(&alice)
            .header("If-None-Match", &tag),
    )
    .await?;
    assert_eq!(again.status, 304);
    assert_eq!(again.body, Value::Null);

    assert!(update_recipe_name(&pool, ALICE, tart, "Tarte fine").await?);
    let changed = send(
        client()?
            .get(&path)
            .bearer_auth(&alice)
            .header("If-None-Match", &tag),
    )
    .await?;
    assert_eq!(changed.status, 200);
    assert_ne!(changed.headers.get("etag"), Some(&tag));
    assert_eq!(changed.body["name"], "Tarte fine");
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn only_a_token_allowing_it_deletes_the_account(pool: PgPool) -> Result<()> {
    let (alice, bob, _, soup) = two_users(&pool).await?;
    let address = serve(&pool).await?;
    let delete = |secret: String| {
        let url = format!("http://{address}/v1/me");
        async move { send(client()?.delete(url).bearer_auth(secret)).await }
    };

    // A personal key, even read and write, does not delete an account
    let writer = tokens::create_with(
        &pool,
        Owner::telegram(ALICE),
        Realm::Production,
        Access::ReadWrite,
    )
    .await?;
    for secret in [alice.clone(), writer.secret] {
        let refused = delete(secret).await?;
        assert!(
            is_problem(&refused, 403, "insufficient_scope"),
            "{}",
            refused.body
        );
    }
    assert!(get_or_create_user(&pool, ALICE, None).await?.id > 0);

    // As the mobile apps' tokens will (M4)
    sqlx::query("UPDATE api_tokens SET scopes = array_append(scopes, 'account:delete')")
        .execute(&pool)
        .await?;
    let deleted = delete(alice.clone()).await?;
    assert_eq!(deleted.status, 204);
    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE telegram_id = $1")
        .bind(ALICE)
        .fetch_one(&pool)
        .await?;
    assert_eq!(users, 0);
    // The key went with the account
    let after = get(address, "/v1/me", Some(&alice)).await?;
    assert!(is_problem(&after, 401, "unauthorized"));
    // Bob is untouched
    let soup_card = get(address, &format!("/v1/recipes/{soup}"), Some(&bob)).await?;
    assert_eq!(soup_card.status, 200);
    Ok(())
}

#[tokio::test]
async fn the_committed_contract_is_the_one_the_server_makes() -> Result<()> {
    let made = just_ingredients::doors::api::openapi_yaml()?;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../contracts/openapi.yaml");
    if std::env::var_os("UPDATE_CONTRACT").is_some() {
        std::fs::write(&path, &made)?;
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == made,
        "contracts/openapi.yaml is not the document the server makes: run \
         `UPDATE_CONTRACT=1 cargo test --test api_tests the_committed_contract` and commit it"
    );
    Ok(())
}

#[sqlx::test(migrations = false)]
#[ignore = "requires Postgres: set DATABASE_URL and run with --include-ignored"]
async fn the_contract_is_served_without_a_token(pool: PgPool) -> Result<()> {
    init_database_schema(&pool).await?;
    let address = serve(&pool).await?;
    let document = get(address, "/v1/openapi.json", None).await?;
    assert_eq!(document.status, 200);
    assert_eq!(document.body["info"]["version"], "1");
    assert!(document.body["paths"]["/v1/recipes/{id}"]["get"].is_object());
    Ok(())
}
