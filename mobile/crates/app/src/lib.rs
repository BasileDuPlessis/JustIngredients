//! The Crux core (plan §6, M5). It does no I/O: it asks for effects, which the router of
//! `shared` sends to a Rust executor (`effects`) or to the native shell.
//!
//! Four screens: sign-in, the list (with its search), a recipe (unit views and scaling,
//! computed here with `domain`, so also offline), the settings (with sign-out and account
//! deletion). The shells draw the `ViewModel`, send `Event`s and run their effects; they hold
//! no logic.

pub mod api;
pub mod auth;
mod http;
mod list;
pub mod model;
pub mod ops;
mod recipe;
mod session;
pub mod texts;
pub mod view;

use crux_core::{App, Command, macros::effect, render::RenderOperation};
use crux_http::protocol::HttpRequest;
use facet::Facet;
use serde::{Deserialize, Serialize};

pub use auth::{Platform, Session};
pub use model::{Call, Model, Sent};
pub use ops::{
    BrowserOperation, BrowserOutput, CacheOperation, CacheOutput, Cached, CachedIngredient,
    CachedRecipe, Entry, KeepAwakeOperation, Lang, Profile, RandomOperation, SecureStoreOperation,
    SecureStoreOutput, Settings, Units,
};
pub use view::ViewModel;

use api::Reply;

/// What the shell gives at launch.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct StartConfig {
    /// The server's origin: "<https://just-ingredients.fly.dev>" (staging: its own host).
    pub server: String,
    pub platform: Platform,
    /// The phone's locale ("fr-FR", "en-US"): the language of the texts.
    pub locale: String,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[repr(C)]
pub enum Event {
    // From the shell
    /// Once, when the core is created.
    Start(StartConfig),
    /// The app comes back to the foreground: the list and the open recipes are refreshed.
    Resume,
    /// The phone has a network again: if something was offline, the list and the open
    /// recipes are refreshed. Sent by the shell at each new network; ignored otherwise.
    Online,
    SignIn,
    SignOut,
    AskDeleteAccount,
    CancelDeleteAccount,
    ConfirmDeleteAccount,
    /// Pull to refresh.
    Refresh,
    /// Pull to refresh on the recipe on top.
    RefreshRecipe,
    /// The search field changed: filters the list on the phone at once.
    SetQuery(String),
    /// The search was submitted: asks the server, best results first.
    Search,
    /// Opens a recipe of the list, or a linked one (at the scale of the open recipe).
    OpenRecipe(i64),
    /// Back from the recipe on top.
    LeaveRecipe,
    /// The unit view of the recipe on top.
    SetUnits(Units),
    /// "x2", "4 oeufs", "d24 -> d28", "4 à 6 personnes"; empty: not scaled.
    SetScale(String),
    SetKeepAwake(bool),
    /// The language of measures; `None` follows the account.
    SetLang(Option<Lang>),
    /// The unit view of newly opened recipes; `None` follows the account.
    SetDefaultUnits(Option<Units>),
    /// The phone's language changed while the app runs ("fr-FR"): the texts follow it.
    SetLocale(String),

    // Answers to effects, never sent by the shell
    #[serde(skip)]
    #[facet(skip)]
    SessionRead(SecureStoreOutput),
    #[serde(skip)]
    #[facet(skip)]
    CacheRead(CacheOutput),
    #[serde(skip)]
    #[facet(skip)]
    RandomGiven(Vec<u8>),
    #[serde(skip)]
    #[facet(skip)]
    BrowserBack(BrowserOutput),
    #[serde(skip)]
    #[facet(skip)]
    SignedIn(#[facet(opaque)] Reply),
    #[serde(skip)]
    #[facet(skip)]
    Renewed(u64, #[facet(opaque)] Reply),
    #[serde(skip)]
    #[facet(skip)]
    Answered(#[facet(opaque)] Sent, #[facet(opaque)] Reply),
    #[serde(skip)]
    #[facet(skip)]
    RecipeRead(u64, CacheOutput),
    /// A write that needs no follow-up (cache, secure store); a failure is logged.
    #[serde(skip)]
    #[facet(skip)]
    Written(bool),
}

// The effects that reach the shell come first, in the order of the FFI enum of `shared`
// (bincode encodes the variant index): Render, SecureStore, Browser, KeepAwake. Then those run
// in Rust (`effects`, M6): Http, Cache, Random.
#[effect(facet_typegen)]
#[derive(Debug)]
pub enum Effect {
    Render(RenderOperation),
    SecureStore(SecureStoreOperation),
    Browser(BrowserOperation),
    KeepAwake(KeepAwakeOperation),
    Http(HttpRequest),
    Cache(CacheOperation),
    Random(RandomOperation),
}

#[derive(Default)]
pub struct JustIngredients;

impl App for JustIngredients {
    type Model = Model;
    type Event = Event;
    type ViewModel = ViewModel;
    type Effect = Effect;

    fn update(&self, event: Event, model: &mut Model) -> Command<Effect, Event> {
        match event {
            Event::Start(config) => session::start(model, &config),
            Event::Refresh => list::refresh(model),
            Event::Resume => list::refresh(model).and(recipe::reload_all(model)),
            Event::Online => {
                if model.list.offline || model.stack.iter().any(|recipe| recipe.offline) {
                    list::refresh(model).and(recipe::reload_all(model))
                } else {
                    Command::done()
                }
            }
            Event::RefreshRecipe => recipe::reload_top(model),
            Event::SignIn => session::sign_in(model),
            Event::SignOut => session::sign_out(model, None),
            Event::AskDeleteAccount => session::ask_delete(model, true),
            Event::CancelDeleteAccount => session::ask_delete(model, false),
            Event::ConfirmDeleteAccount => session::delete_account(model),
            Event::SetQuery(query) => list::set_query(model, query),
            Event::Search => list::search(model),
            Event::OpenRecipe(id) => recipe::open(model, id),
            Event::LeaveRecipe => recipe::leave(model),
            Event::SetUnits(units) => recipe::set_units(model, units),
            Event::SetScale(text) => recipe::set_scale(model, &text),
            Event::SetKeepAwake(on) => recipe::keep_awake(model, on),
            Event::SetLang(lang) => session::set_lang(model, lang),
            Event::SetDefaultUnits(units) => session::set_default_units(model, units),
            Event::SetLocale(locale) => session::set_locale(model, &locale),
            Event::SessionRead(output) => session::session_read(model, output),
            Event::CacheRead(output) => session::cache_read(model, output),
            Event::RandomGiven(bytes) => session::random_given(model, &bytes),
            Event::BrowserBack(output) => session::browser_back(model, output),
            Event::SignedIn(reply) => session::signed_in(model, reply),
            Event::Renewed(epoch, reply) => http::renewed(model, epoch, reply),
            Event::Answered(sent, reply) => http::answered(model, sent, reply),
            Event::RecipeRead(key, output) => recipe::cache_read(model, key, output),
            Event::Written(ok) => {
                if !ok {
                    tracing::warn!("a write to the phone's storage failed");
                }
                Command::done()
            }
        }
    }

    fn view(&self, model: &Model) -> ViewModel {
        view::view(model)
    }
}
