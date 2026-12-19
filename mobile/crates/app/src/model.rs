//! The state of the app, held by the core and never sent to the shell as is: `view` turns it
//! into the `ViewModel`.

use domain::scaling::Scale;

use crate::api::Server;
use crate::auth::{Attempt, Platform, Session};
use crate::ops::{CachedRecipe, Entry, Lang, Profile, Settings, Units};
use crate::texts::Notice;

#[derive(Debug, Default)]
pub struct Model {
    /// From `Start`; `None` before it, or if the server address is wrong.
    pub(crate) config: Option<Config>,
    /// The phone's language, for the texts.
    pub(crate) lang: Lang,
    pub(crate) phase: Phase,
    pub(crate) auth: Auth,
    pub(crate) profile: Option<Profile>,
    pub(crate) settings: Settings,
    pub(crate) list: List,
    /// The recipes open above the list, the last one on top.
    pub(crate) stack: Vec<Recipe>,
    /// Gives each opened recipe its key: the same recipe may be open twice (linked recipes).
    pub(crate) next_key: u64,
    pub(crate) keep_awake: bool,
    pub(crate) account: Account,
    /// The cache read asked at launch is still to come. A sign-in drops it: what it holds may
    /// be an earlier account's.
    pub(crate) cache_pending: bool,
    /// Bumped at each sign-in and sign-out, never reset: an answer to a request of an earlier
    /// session (a slow `/v1` call or token renewal) is dropped, not given to the next account.
    pub(crate) epoch: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct Config {
    pub(crate) server: Server,
    pub(crate) platform: Platform,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Reading the saved session.
    #[default]
    Starting,
    SignedOut,
    SignedIn,
}

#[derive(Debug, Default)]
pub(crate) struct Auth {
    pub(crate) session: Option<Session>,
    /// Bumped at each new token: an answer to a request sent with an older one is sent again.
    pub(crate) generation: u32,
    pub(crate) attempt: Option<Attempt>,
    /// Signing in: from the button to the tokens.
    pub(crate) signing_in: bool,
    pub(crate) refreshing: bool,
    /// The requests refused while the token is renewed, sent again after.
    pub(crate) waiting: Vec<Call>,
    pub(crate) notice: Option<Notice>,
}

#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools)] // independent states of one screen
pub(crate) struct List {
    pub(crate) entries: Vec<Entry>,
    /// Bumped at each refresh: pages of an older one are ignored.
    pub(crate) generation: u64,
    /// The pages of the refresh under way.
    pub(crate) incoming: Vec<Entry>,
    pub(crate) loading: bool,
    /// The entries come from the server (not from the cache).
    pub(crate) fresh: bool,
    pub(crate) offline: bool,
    pub(crate) notice: Option<Notice>,
    /// What the search field holds.
    pub(crate) query: String,
    /// The server's answer to a search, for the query it was asked.
    pub(crate) found: Option<(String, Vec<Entry>)>,
    /// The query sent, until it is answered.
    pub(crate) searching: Option<String>,
    pub(crate) searched_offline: bool,
}

#[derive(Debug)]
pub(crate) struct Recipe {
    pub(crate) key: u64,
    pub(crate) id: i64,
    /// From the list, until the recipe is read.
    pub(crate) entry: Option<Entry>,
    pub(crate) data: Option<CachedRecipe>,
    pub(crate) loading: bool,
    pub(crate) offline: bool,
    pub(crate) gone: bool,
    pub(crate) notice: Option<Notice>,
    /// `None`: the default of the settings.
    pub(crate) units: Option<Units>,
    pub(crate) scale: Option<Scale>,
    pub(crate) scale_input: String,
    pub(crate) scale_error: Option<Notice>,
}

#[derive(Debug, Default)]
pub(crate) struct Account {
    pub(crate) confirming_delete: bool,
    pub(crate) deleting: bool,
    pub(crate) notice: Option<Notice>,
}

/// A request to `/v1`, kept to be sent again after the token is renewed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Me,
    Page {
        generation: u64,
        cursor: Option<String>,
        number: u32,
    },
    Search {
        query: String,
    },
    Recipe {
        key: u64,
        id: i64,
        etag: Option<String>,
    },
    DeleteMe,
}

/// A request as sent: with which token, and whether it is already a second try.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub call: Call,
    /// The model's `epoch` when it was sent.
    pub epoch: u64,
    pub generation: u32,
    pub retried: bool,
}

impl Model {
    /// The language of measures: the phone's choice, else the account's.
    pub(crate) fn units_lang(&self) -> Lang {
        self.settings
            .lang
            .or(self.profile.map(|profile| profile.lang))
            .unwrap_or_default()
    }

    /// The unit view of a newly opened recipe.
    pub(crate) fn default_units(&self) -> Units {
        self.settings
            .units
            .or(self.profile.map(|profile| profile.units))
            .unwrap_or_default()
    }

    pub(crate) fn recipe_mut(&mut self, key: u64) -> Option<&mut Recipe> {
        self.stack.iter_mut().find(|recipe| recipe.key == key)
    }

    /// Back to a signed-out app, keeping the configuration, the phone's language and its
    /// settings.
    pub(crate) fn reset(&mut self, notice: Option<Notice>) {
        let config = self.config.take();
        let (lang, settings) = (self.lang, self.settings);
        let epoch = self.epoch.wrapping_add(1);
        *self = Self {
            config,
            lang,
            settings,
            epoch,
            phase: Phase::SignedOut,
            ..Self::default()
        };
        self.auth.notice = notice;
    }
}
