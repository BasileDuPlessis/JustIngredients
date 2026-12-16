//! Users: lookup and creation, unit view preference, last visit.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use sqlx::postgres::PgPool;
use tracing::{debug, error};

/// Represents a user in the database
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct User {
    pub id: i64,
    pub telegram_id: i64,
    pub language_code: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// How the recipe cards of `telegram_id` show measures; the default (French units) for a user
/// who never chose, or not saved yet.
pub async fn unit_view(pool: &PgPool, telegram_id: i64) -> Result<crate::unit_view::UnitView> {
    let saved: Option<String> =
        sqlx::query_scalar("SELECT unit_view FROM users WHERE telegram_id = $1")
            .bind(telegram_id)
            .fetch_optional(pool)
            .await
            .context("Failed to read the unit view")?;
    Ok(saved
        .as_deref()
        .and_then(crate::unit_view::UnitView::parse)
        .unwrap_or_default())
}

/// Saves the unit view `telegram_id` chose, creating the user when needed.
pub async fn set_unit_view(
    pool: &PgPool,
    telegram_id: i64,
    language_code: Option<&str>,
    view: crate::unit_view::UnitView,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO users (telegram_id, language_code, unit_view) VALUES ($1, $2, $3) \
         ON CONFLICT (telegram_id) DO UPDATE SET unit_view = EXCLUDED.unit_view, \
         updated_at = CURRENT_TIMESTAMP",
    )
    .bind(telegram_id)
    .bind(language_code.unwrap_or("en"))
    .bind(view.as_str())
    .execute(pool)
    .await
    .context("Failed to save the unit view")?;
    Ok(())
}

// --- Usage history (plan O3, `specs/tasks/observability.md`) ---

/// Records a visit of `telegram_id` now: `users.last_seen_at` (the user is created when needed),
/// the language Telegram gives for them (kept when it gives none: the engine composes texts in
/// it), and one more active user for the day, Paris time, at the user's first visit of the day.
pub async fn record_user_seen(
    pool: &PgPool,
    telegram_id: i64,
    language_code: Option<&str>,
) -> Result<()> {
    // One statement: `previous` sees the row as it was before `seen` updates it
    sqlx::query(
        "WITH previous AS (SELECT last_seen_at FROM users WHERE telegram_id = $1), \
         seen AS ( \
             INSERT INTO users (telegram_id, language_code, last_seen_at) \
             VALUES ($1, COALESCE($2, 'en'), now()) \
             ON CONFLICT (telegram_id) DO UPDATE \
             SET last_seen_at = now(), language_code = COALESCE($2, users.language_code) \
             RETURNING 1 \
         ) \
         INSERT INTO usage_days (day, active_users) \
         SELECT (now() AT TIME ZONE 'Europe/Paris')::date, 1 FROM seen LEFT JOIN previous ON true \
         WHERE previous.last_seen_at IS NULL \
            OR (previous.last_seen_at AT TIME ZONE 'Europe/Paris')::date \
               < (now() AT TIME ZONE 'Europe/Paris')::date \
         ON CONFLICT (day) DO UPDATE SET active_users = usage_days.active_users + 1",
    )
    .bind(telegram_id)
    .bind(language_code)
    .execute(pool)
    .await
    .context("Failed to record the user's visit")?;
    Ok(())
}

/// Deletes the user of `telegram_id` and everything kept for them, in one transaction: their
/// recipes and ingredients (the links between recipes go with them), the bot's messages and
/// dialogue in their chat, their photo imports and daily photo counts, their unfinished OAuth
/// sign-ins, then the user (keys, grants, codes and events go with it). Whether there was a user.
/// The daily usage counts are not per user and stay.
pub async fn delete_user_and_data(pool: &PgPool, telegram_id: i64) -> Result<bool> {
    let mut tx = pool.begin().await.context("Failed to start the deletion")?;
    let user_id: Option<i64> =
        sqlx::query_scalar("SELECT id FROM users WHERE telegram_id = $1 FOR UPDATE")
            .bind(telegram_id)
            .fetch_optional(&mut *tx)
            .await
            .context("Failed to find the user to delete")?;
    // `ingredients.user_id` and `recipes.telegram_id` do not cascade (migrations 1 and 9)
    sqlx::query(
        "DELETE FROM ingredients WHERE user_id = $1 \
         OR recipe_id IN (SELECT id FROM recipes WHERE telegram_id = $2)",
    )
    .bind(user_id)
    .bind(telegram_id)
    .execute(&mut *tx)
    .await
    .context("Failed to delete the ingredients")?;
    // A private chat's id is the user's
    for (table, column) in [
        ("recipes", "telegram_id"),
        ("chat_messages", "chat_id"),
        ("dialogues", "chat_id"),
        ("user_photo_days", "telegram_id"),
        ("photo_imports", "telegram_id"),
        ("oauth_requests", "telegram_id"),
        ("users", "telegram_id"),
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE {column} = $1"))
            .bind(telegram_id)
            .execute(&mut *tx)
            .await
            .with_context(|| format!("Failed to delete from {table}"))?;
    }
    tx.commit().await.context("Failed to commit the deletion")?;
    Ok(user_id.is_some())
}

/// Get or create a user by Telegram ID
pub async fn get_or_create_user(
    pool: &PgPool,
    telegram_id: i64,
    language_code: Option<&str>,
) -> Result<User> {
    debug!(telegram_id = %telegram_id, "Starting get_or_create_user");

    // Try to get existing user
    debug!(telegram_id = %telegram_id, "Attempting to find existing user");
    match get_user_by_telegram_id(pool, telegram_id).await {
        Ok(Some(user)) => {
            debug!(telegram_id = %telegram_id, user_id = %user.id, "Found existing user, returning");
            return Ok(user);
        }
        Ok(None) => {
            debug!(telegram_id = %telegram_id, "No existing user found, will create new user");
        }
        Err(e) => {
            error!(telegram_id = %telegram_id, error = %e, "Error looking up existing user");
            return Err(e);
        }
    }

    // Create new user
    let language_code = language_code.unwrap_or("en");
    debug!(telegram_id = %telegram_id, language_code = %language_code, "Attempting to create new user");

    let insert_result = sqlx::query_as::<_, User>(
        "INSERT INTO users (telegram_id, language_code) VALUES ($1, $2) RETURNING id, telegram_id, COALESCE(language_code, 'en') AS language_code, created_at, updated_at"
    )
    .bind(telegram_id)
    .bind(language_code)
    .fetch_one(pool)
    .await;

    match insert_result {
        Ok(row) => {
            let user = row;

            debug!(telegram_id = %telegram_id, user_id = %user.id, returned_telegram_id = %user.telegram_id, "User insert succeeded, verifying data");

            // Verify that the created user has the correct telegram_id
            if user.telegram_id != telegram_id {
                error!(
                    expected_telegram_id = %telegram_id,
                    actual_telegram_id = %user.telegram_id,
                    user_id = %user.id,
                    "CRITICAL: User creation returned wrong telegram_id!"
                );
                return Err(anyhow::anyhow!(
                    "User creation returned wrong telegram_id: expected {}, got {}",
                    telegram_id,
                    user.telegram_id
                ));
            }

            debug!(user_id = %user.id, telegram_id = %user.telegram_id, "User created and verified successfully");
            Ok(user)
        }
        Err(e) => {
            error!(telegram_id = %telegram_id, language_code = %language_code, error = %e, "User insert failed");
            Err(e.into())
        }
    }
}

/// Get a user by Telegram ID
pub async fn get_user_by_telegram_id(pool: &PgPool, telegram_id: i64) -> Result<Option<User>> {
    debug!(telegram_id = %telegram_id, "Getting user by telegram_id");

    let row = sqlx::query_as::<_, User>("SELECT id, telegram_id, COALESCE(language_code, 'en') AS language_code, created_at, updated_at FROM users WHERE telegram_id = $1")
        .bind(telegram_id)
        .fetch_optional(pool)
        .await
        .context("Failed to get user by telegram_id")?;

    match row {
        Some(row) => {
            let user = row;
            debug!("User found with ID: {}", user.id);
            Ok(Some(user))
        }
        None => {
            debug!("No user found with telegram_id: {telegram_id}");
            Ok(None)
        }
    }
}

/// The id of the user of `telegram_id`, inside a transaction that writes something they own:
/// the row is created when needed (with `language_code`, "en" without) and stays locked until
/// the transaction ends, so concurrent writes for the same user wait for each other.
pub(crate) async fn user_id_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    telegram_id: i64,
    language_code: Option<&str>,
) -> Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO users (telegram_id, language_code) VALUES ($1, $2) \
         ON CONFLICT (telegram_id) DO UPDATE SET telegram_id = EXCLUDED.telegram_id \
         RETURNING id",
    )
    .bind(telegram_id)
    .bind(language_code.unwrap_or("en"))
    .fetch_one(&mut **tx)
    .await
    .context("Failed to get or create the user")
}
