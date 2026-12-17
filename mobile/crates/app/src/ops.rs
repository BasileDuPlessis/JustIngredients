//! The operations of the effects the core asks for, besides `Render` and `Http`.
//!
//! Executed by the shell (Swift, Kotlin): `SecureStore` (Keychain, Keystore), `Browser`
//! (`ASWebAuthenticationSession`, Custom Tabs), `KeepAwake`. Executed in Rust (`effects`,
//! M6): `Cache` (rusqlite) and `Random` (the system's generator).
//!
//! What the executors must guarantee is written on each operation: it is the contract of M6, M7
//! and M8.

use crux_core::capability::Operation;
use facet::Facet;
use serde::{Deserialize, Serialize};

use crate::auth::Session;

/// The language of the measures (unit names, decimal comma), as the bot's.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub enum Lang {
    #[default]
    Fr,
    En,
}

impl Lang {
    /// `fr`, `en`; anything else is `None`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "fr" => Some(Self::Fr),
            "en" => Some(Self::En),
            _ => None,
        }
    }

    /// The language of a locale ("fr-FR", "`fr_CA`", "en-US"): French or, else, English.
    #[must_use]
    pub fn of_locale(locale: &str) -> Self {
        if locale.to_ascii_lowercase().starts_with("fr") {
            Self::Fr
        } else {
            Self::En
        }
    }

    #[must_use]
    pub const fn is_french(self) -> bool {
        matches!(self, Self::Fr)
    }
}

/// How measures are shown: `domain::unit_view::UnitView`, which does not cross the FFI.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub enum Units {
    /// As in the recipe.
    Recipe,
    /// In grams, for a kitchen scale.
    Weight,
    /// g, cl, spoons (the default).
    #[default]
    French,
    /// Cups, ounces.
    Us,
}

impl Units {
    pub fn parse(text: &str) -> Option<Self> {
        domain::unit_view::UnitView::parse(text).map(Self::from)
    }

    #[must_use]
    pub const fn view(self) -> domain::unit_view::UnitView {
        use domain::unit_view::UnitView;
        match self {
            Self::Recipe => UnitView::Recipe,
            Self::Weight => UnitView::Weight,
            Self::French => UnitView::French,
            Self::Us => UnitView::Us,
        }
    }
}

impl From<domain::unit_view::UnitView> for Units {
    fn from(view: domain::unit_view::UnitView) -> Self {
        use domain::unit_view::UnitView;
        match view {
            UnitView::Recipe => Self::Recipe,
            UnitView::Weight => Self::Weight,
            UnitView::French => Self::French,
            UnitView::Us => Self::Us,
        }
    }
}

/// The account's own settings, as `/v1/me` gave them last.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Profile {
    pub lang: Lang,
    pub units: Units,
}

/// The phone's own choices; `None` follows the account.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Settings {
    pub lang: Option<Lang>,
    pub units: Option<Units>,
}

/// A recipe of the list.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: i64,
    pub name: String,
    pub memo: Option<String>,
}

/// A recipe as saved, what is needed to show it in any view, offline.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CachedRecipe {
    pub id: i64,
    pub name: Option<String>,
    pub memo: Option<String>,
    pub english_recipe: bool,
    pub ingredients: Vec<CachedIngredient>,
    pub linked: Vec<Entry>,
    /// The `ETag` of the answer, for `If-None-Match`.
    pub etag: Option<String>,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CachedIngredient {
    pub name: String,
    pub quantity: Option<f64>,
    pub unit: Option<String>,
}

/// What the cache holds, read at launch.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Cached {
    pub profile: Option<Profile>,
    pub settings: Settings,
    /// In the server's order.
    pub recipes: Vec<Entry>,
}

/// The local cache (SQLite, M6). The executor runs the operations **one after the other, in the
/// order asked**: a `Clear` asked before a `SaveList` is done before it.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[repr(C)]
pub enum CacheOperation {
    Load,
    SaveProfile(Profile),
    SaveSettings(Settings),
    /// Replaces the list; the cached recipes that are not in it are dropped.
    SaveList(Vec<Entry>),
    LoadRecipe(i64),
    SaveRecipe(CachedRecipe),
    DeleteRecipe(i64),
    /// Everything, at sign-out, account deletion and before another sign-in.
    Clear,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[repr(C)]
pub enum CacheOutput {
    Loaded(Cached),
    Recipe(Option<CachedRecipe>),
    Done,
    /// Storage failed; the detail is logged by the executor, never shown.
    Failed,
}

impl Operation for CacheOperation {
    type Output = CacheOutput;
}

/// The tokens' safe (Keychain on iOS, Keystore-encrypted storage on Android), on this device
/// only, never in backups.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum SecureStoreOperation {
    Load,
    Save(Session),
    Delete,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum SecureStoreOutput {
    /// `None`: nothing saved.
    Loaded(Option<Session>),
    Done,
    Failed,
}

impl Operation for SecureStoreOperation {
    type Output = SecureStoreOutput;
}

/// Opens `url` in the system's sign-in browser and waits for the browser to come back on
/// `callback` (an `https` Universal Link or App Link, no custom scheme).
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BrowserOperation {
    pub url: String,
    pub callback: String,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum BrowserOutput {
    /// The full URL the browser came back with.
    Callback(String),
    /// Closed by the person.
    Cancelled,
    Failed,
}

impl Operation for BrowserOperation {
    type Output = BrowserOutput;
}

/// Keeps the screen on (or lets it sleep again) while a recipe is open: the cook's hands are
/// busy. A notification: nothing comes back.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeepAwakeOperation {
    pub on: bool,
}

impl Operation for KeepAwakeOperation {
    type Output = ();
}

/// `bytes` random bytes from the system's secure generator.
#[derive(Facet, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RandomOperation {
    pub bytes: u32,
}

impl Operation for RandomOperation {
    type Output = Vec<u8>;
}
