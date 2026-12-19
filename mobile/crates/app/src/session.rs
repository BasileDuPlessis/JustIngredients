//! Launch, signing in and out, the account (`/v1/me`, its deletion) and the settings.

use crux_core::{Command, render::render};

use crate::api::{self, Reply, Server};
use crate::auth::{self, Attempt, Refusal, Session};
use crate::model::{Call, Config, Model, Phase};
use crate::ops::{
    BrowserOperation, BrowserOutput, CacheOperation, CacheOutput, KeepAwakeOperation, Lang,
    Profile, RandomOperation, SecureStoreOperation, SecureStoreOutput, Units,
};
use crate::texts::Notice;
use crate::{Effect, Event, StartConfig, http, list};

pub(crate) fn start(model: &mut Model, start: &StartConfig) -> Command<Effect, Event> {
    if model.config.is_some() {
        return Command::done();
    }
    model.lang = Lang::of_locale(&start.locale);
    let Some(server) = Server::parse(&start.server) else {
        tracing::error!("the server address given at launch is not an https origin");
        model.phase = Phase::SignedOut;
        model.auth.notice = Some(Notice::BadConfig);
        return render();
    };
    model.config = Some(Config {
        server,
        platform: start.platform,
    });
    model.phase = Phase::Starting;
    model.cache_pending = true;
    render()
        .and(Command::request_from_shell(SecureStoreOperation::Load).then_send(Event::SessionRead))
        .and(Command::request_from_shell(CacheOperation::Load).then_send(Event::CacheRead))
}

pub(crate) fn session_read(model: &mut Model, output: SecureStoreOutput) -> Command<Effect, Event> {
    if model.phase != Phase::Starting {
        return Command::done();
    }
    match output {
        SecureStoreOutput::Loaded(Some(session)) => {
            model.auth.session = Some(session);
            model.phase = Phase::SignedIn;
            http::send(model, Call::Me).and(list::refresh(model))
        }
        SecureStoreOutput::Loaded(None) | SecureStoreOutput::Done => {
            model.phase = Phase::SignedOut;
            render()
        }
        SecureStoreOutput::Failed => {
            tracing::warn!("the saved session could not be read");
            model.phase = Phase::SignedOut;
            render()
        }
    }
}

/// The cache, read at launch: shown until the server answers.
pub(crate) fn cache_read(model: &mut Model, output: CacheOutput) -> Command<Effect, Event> {
    if !std::mem::take(&mut model.cache_pending) {
        return Command::done();
    }
    let CacheOutput::Loaded(cached) = output else {
        tracing::warn!("the cache could not be read");
        return Command::done();
    };
    if model.profile.is_none() {
        model.profile = cached.profile;
    }
    model.settings = cached.settings;
    if !model.list.fresh && model.list.entries.is_empty() {
        model.list.entries = cached.recipes;
    }
    render()
}

pub(crate) fn sign_in(model: &mut Model) -> Command<Effect, Event> {
    if model.config.is_none() {
        model.auth.notice = Some(Notice::BadConfig);
        return render();
    }
    if model.auth.signing_in || model.phase == Phase::SignedIn {
        return Command::done();
    }
    model.auth.signing_in = true;
    model.auth.notice = None;
    render().and(
        Command::request_from_shell(RandomOperation {
            #[allow(clippy::cast_possible_truncation)]
            bytes: auth::RANDOM_BYTES as u32,
        })
        .then_send(Event::RandomGiven),
    )
}

pub(crate) fn random_given(model: &mut Model, bytes: &[u8]) -> Command<Effect, Event> {
    if !model.auth.signing_in {
        return Command::done();
    }
    let Some(config) = &model.config else {
        return Command::done();
    };
    let attempt = Attempt::from_random(bytes);
    let url = attempt
        .as_ref()
        .and_then(|attempt| attempt.authorize_url(&config.server, config.platform));
    let (Some(attempt), Some(url)) = (attempt, url) else {
        tracing::error!("no sign-in could be started");
        return sign_in_failed(model, Notice::SignInFailed);
    };
    let callback = auth::redirect_uri(&config.server);
    model.auth.attempt = Some(attempt);
    Command::request_from_shell(BrowserOperation { url, callback }).then_send(Event::BrowserBack)
}

pub(crate) fn browser_back(model: &mut Model, output: BrowserOutput) -> Command<Effect, Event> {
    let (Some(attempt), Some(config)) = (model.auth.attempt.take(), &model.config) else {
        return Command::done();
    };
    match output {
        BrowserOutput::Callback(callback) => match attempt.code(&callback, &config.server) {
            Ok(code) => {
                let form = attempt.code_form(&code, &config.server, config.platform);
                http::post_token(model, &form, Event::SignedIn)
            }
            Err(Refusal::Denied) => sign_in_failed(model, Notice::SignInDenied),
            Err(Refusal::Invalid) => {
                tracing::warn!("a sign-in callback was refused");
                sign_in_failed(model, Notice::SignInFailed)
            }
        },
        BrowserOutput::Cancelled => {
            model.auth.signing_in = false;
            render()
        }
        BrowserOutput::Failed => sign_in_failed(model, Notice::SignInFailed),
    }
}

fn sign_in_failed(model: &mut Model, notice: Notice) -> Command<Effect, Event> {
    model.auth.signing_in = false;
    model.auth.attempt = None;
    model.auth.notice = Some(notice);
    render()
}

/// The token endpoint answered the code: signed in. What the phone kept of an earlier account
/// is dropped first (the cache runs its operations in order).
pub(crate) fn signed_in(model: &mut Model, reply: Reply) -> Command<Effect, Event> {
    if !model.auth.signing_in {
        return Command::done();
    }
    let answer = match reply {
        Reply::Ok { body, .. } => Reply::json::<api::TokenAnswer>(&body),
        Reply::Refused { status, .. } if status == 429 || status >= 500 => {
            return sign_in_failed(model, Notice::Busy);
        }
        // The code is single-use and may have reached the server: the person starts again.
        Reply::Offline => return sign_in_failed(model, Notice::NoNetwork),
        _ => None,
    };
    let Some(api::TokenAnswer {
        access_token,
        refresh_token: Some(refresh_token),
    }) = answer
    else {
        return sign_in_failed(model, Notice::SignInFailed);
    };
    let session = Session {
        access_token,
        refresh_token,
    };
    model.reset(None);
    model.phase = Phase::SignedIn;
    model.auth.session = Some(session.clone());
    let clear = Command::request_from_shell(CacheOperation::Clear)
        .then_send(|output| Event::Written(output == CacheOutput::Done));
    clear
        .and(save_settings(model))
        .and(save_session(session))
        .and(http::send(model, Call::Me))
        .and(list::refresh(model))
}

pub(crate) fn save_session(session: Session) -> Command<Effect, Event> {
    Command::request_from_shell(SecureStoreOperation::Save(session))
        .then_send(|output| Event::Written(output == SecureStoreOutput::Done))
}

fn forget_session() -> Command<Effect, Event> {
    Command::request_from_shell(SecureStoreOperation::Delete)
        .then_send(|output| Event::Written(output == SecureStoreOutput::Done))
}

fn screen_may_sleep(model: &Model) -> Command<Effect, Event> {
    if model.keep_awake {
        Command::notify_shell(KeepAwakeOperation { on: false }).into()
    } else {
        Command::done()
    }
}

/// Signed out by the person (or after deleting the account): nothing stays on the phone.
/// The tokens stay valid on the server until they expire (no revocation endpoint yet); the bot's
/// `/cle` revokes them.
pub(crate) fn sign_out(model: &mut Model, notice: Option<Notice>) -> Command<Effect, Event> {
    if model.phase != Phase::SignedIn {
        return Command::done();
    }
    let awake = screen_may_sleep(model);
    model.reset(notice);
    model.settings = crate::ops::Settings::default();
    awake
        .and(forget_session())
        .and(
            Command::request_from_shell(CacheOperation::Clear)
                .then_send(|output| Event::Written(output == CacheOutput::Done)),
        )
        .and(render())
}

/// The session ended on the server's side: sign in again. The cache stays until then.
pub(crate) fn expired(model: &mut Model) -> Command<Effect, Event> {
    let awake = screen_may_sleep(model);
    model.reset(Some(Notice::SessionExpired));
    awake.and(forget_session()).and(render())
}

pub(crate) fn me_answered(model: &mut Model, reply: Reply) -> Command<Effect, Event> {
    let Reply::Ok { body, .. } = reply else {
        return Command::done();
    };
    let Some(me) = Reply::json::<api::Profile>(&body) else {
        return Command::done();
    };
    let profile = Profile {
        lang: Lang::parse(&me.lang).unwrap_or_default(),
        units: Units::parse(&me.unit_view).unwrap_or_default(),
    };
    if model.profile == Some(profile) {
        return Command::done();
    }
    model.profile = Some(profile);
    render().and(
        Command::request_from_shell(CacheOperation::SaveProfile(profile))
            .then_send(|output| Event::Written(output == CacheOutput::Done)),
    )
}

pub(crate) fn ask_delete(model: &mut Model, asking: bool) -> Command<Effect, Event> {
    if model.phase != Phase::SignedIn || model.account.deleting {
        return Command::done();
    }
    model.account.confirming_delete = asking;
    model.account.notice = None;
    render()
}

pub(crate) fn delete_account(model: &mut Model) -> Command<Effect, Event> {
    if !model.account.confirming_delete || model.account.deleting {
        return Command::done();
    }
    model.account.confirming_delete = false;
    model.account.deleting = true;
    render().and(http::send(model, Call::DeleteMe))
}

pub(crate) fn deleted(model: &mut Model, reply: &Reply) -> Command<Effect, Event> {
    model.account.deleting = false;
    model.account.notice = match reply {
        Reply::Ok { .. } => return sign_out(model, Some(Notice::AccountDeleted)),
        Reply::Refused { status: 403, .. } => Some(Notice::DeleteRefused),
        Reply::Refused { status, .. } if *status == 429 || *status >= 500 => Some(Notice::Busy),
        Reply::Offline => Some(Notice::NoNetwork),
        _ => Some(Notice::Failed),
    };
    render()
}

fn save_settings(model: &Model) -> Command<Effect, Event> {
    Command::request_from_shell(CacheOperation::SaveSettings(model.settings))
        .then_send(|output| Event::Written(output == CacheOutput::Done))
}

pub(crate) fn set_lang(model: &mut Model, lang: Option<Lang>) -> Command<Effect, Event> {
    model.settings.lang = lang;
    render().and(save_settings(model))
}

/// Only the texts change: the language of measures is a setting of its own.
pub(crate) fn set_locale(model: &mut Model, locale: &str) -> Command<Effect, Event> {
    let lang = Lang::of_locale(locale);
    if lang == model.lang {
        return Command::done();
    }
    model.lang = lang;
    render()
}

pub(crate) fn set_default_units(model: &mut Model, units: Option<Units>) -> Command<Effect, Event> {
    model.settings.units = units;
    render().and(save_settings(model))
}
