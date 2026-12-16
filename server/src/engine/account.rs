//! The owner's account: what the other doors show of it, and its deletion (the mobile app must
//! offer one, `specs/tasks/mobile-app.md` §12, decision 3).

use serde::Serialize;
use sqlx::PgPool;

use super::{EngineError, Lang, Owner};
use crate::unit_view::UnitView;

/// What a door shows of the owner: the language of the texts the engine composes for them, and
/// how their recipe cards show measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct Profile {
    pub lang: Lang,
    #[schema(schema_with = super::recipes::unit_view_schema)]
    pub unit_view: UnitView,
}

/// The owner's [`Profile`].
pub async fn profile(pool: &PgPool, owner: Owner) -> Result<Profile, EngineError> {
    let lang = super::language_of(pool, owner).await?;
    let unit_view = crate::db::unit_view(pool, owner.telegram_id()).await?;
    Ok(Profile { lang, unit_view })
}

/// Deletes the owner's account and everything kept for them (`db::delete_user_and_data`): their
/// keys and grants stop working at once. Nothing to delete is not an error. Writing to the bot
/// again later starts a new account.
pub async fn delete(pool: &PgPool, owner: Owner) -> Result<(), EngineError> {
    let existed = crate::db::delete_user_and_data(pool, owner.telegram_id()).await?;
    tracing::info!(existed, "Account deleted");
    Ok(())
}
