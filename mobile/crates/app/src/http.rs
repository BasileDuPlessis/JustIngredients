//! Requests to `/v1` with the access token, and its renewal.
//!
//! On a 401 the core renews the token once (`refresh_token`, rotated by the server), then sends
//! the refused requests again. A second 401, or a refused renewal, ends the session. The retries
//! (429 and 503; network errors for reads only) are the executor's (`effects`), not the core's.

use crux_core::{Command, render::render};
use crux_http::{Method, http::HeaderValue};

use crate::api::Reply;
use crate::auth::{self, Session};
use crate::model::{Call, Model, Phase, Sent};
use crate::texts::Notice;
use crate::{Effect, Event, list, recipe, session};

type Http = crux_http::command::Http<Effect, Event>;

/// `crux_http`'s `header` panics on a value that is not a valid header (documented in its
/// `# Panics`; ADR 3): values are checked first.
fn header_value(value: &str) -> Option<&str> {
    HeaderValue::from_str(value).is_ok().then_some(value)
}

/// Sends `call` with the current token.
pub(crate) fn send(model: &mut Model, call: Call) -> Command<Effect, Event> {
    let sent = Sent {
        call,
        epoch: model.epoch,
        generation: model.auth.generation,
        retried: false,
    };
    request(model, sent)
}

fn request(model: &Model, sent: Sent) -> Command<Effect, Event> {
    let (Some(config), Some(session)) = (&model.config, &model.auth.session) else {
        return Command::done();
    };
    let server = &config.server;
    let url = match &sent.call {
        Call::Me | Call::DeleteMe => server.url("/v1/me", &[]),
        Call::Page { cursor, .. } => match cursor {
            Some(cursor) => server.url("/v1/recipes", &[("cursor", cursor)]),
            None => server.url("/v1/recipes", &[]),
        },
        Call::Search { query } => server.url("/v1/recipes", &[("q", query)]),
        Call::Recipe { id, .. } => server.url(&format!("/v1/recipes/{id}"), &[]),
    };
    let bearer = format!("Bearer {}", session.access_token);
    let (Some(url), Some(bearer)) = (url, header_value(&bearer)) else {
        tracing::error!("a request could not be made");
        return Command::event(Event::Answered(sent, failed()));
    };
    let method = if sent.call == Call::DeleteMe {
        Method::DELETE
    } else {
        Method::GET
    };
    let mut builder = Http::request(method, url)
        .header("authorization", bearer)
        .header("accept", "application/json");
    if let Call::Recipe {
        etag: Some(etag), ..
    } = &sent.call
        && let Some(etag) = header_value(etag)
    {
        builder = builder.header("if-none-match", etag);
    }
    builder
        .build()
        .then_send(move |result| Event::Answered(sent, Reply::from_http(result)))
}

fn failed() -> Reply {
    Reply::Refused {
        status: 0,
        code: "invalid_request".into(),
    }
}

/// A form posted to the token endpoint, its answer sent as `answered`.
pub(crate) fn post_token(
    model: &Model,
    form: &[(String, String)],
    answered: impl FnOnce(Reply) -> Event + Send + 'static,
) -> Command<Effect, Event> {
    let Some(url) = model
        .config
        .as_ref()
        .and_then(|config| config.server.url("/oauth/token", &[]))
    else {
        return Command::event(answered(failed()));
    };
    // Not `body_form`: its encoder (serde_qs-like) writes a list of pairs as `0[0]=grant_type`
    let body = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(form)
        .finish();
    // The type after the body: setting a body sets its own
    Http::request(Method::POST, url)
        .body_string(body)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("accept", "application/json")
        .build()
        .then_send(move |result| answered(Reply::from_http(result)))
}

/// An answer to a `/v1` request.
pub(crate) fn answered(model: &mut Model, sent: Sent, reply: Reply) -> Command<Effect, Event> {
    // An earlier session's answer: it belongs to an account that is no longer here
    if model.phase != Phase::SignedIn || sent.epoch != model.epoch {
        return Command::done();
    }
    if reply == Reply::Unauthorized {
        return unauthorized(model, sent);
    }
    match sent.call {
        Call::Me => session::me_answered(model, reply),
        Call::Page {
            generation,
            cursor: _,
            number,
        } => list::page_answered(model, generation, number, reply),
        Call::Search { query } => list::search_answered(model, &query, reply),
        Call::Recipe { key, id, .. } => recipe::answered(model, key, id, reply),
        Call::DeleteMe => session::deleted(model, &reply),
    }
}

fn unauthorized(model: &mut Model, sent: Sent) -> Command<Effect, Event> {
    if sent.generation < model.auth.generation {
        // Sent with a token renewed since: again with the new one
        return request(
            model,
            Sent {
                generation: model.auth.generation,
                ..sent
            },
        );
    }
    if sent.retried {
        return session::expired(model);
    }
    model.auth.waiting.push(sent.call);
    if model.auth.refreshing {
        return Command::done();
    }
    let (Some(config), Some(session)) = (&model.config, &model.auth.session) else {
        return session::expired(model);
    };
    model.auth.refreshing = true;
    let form = auth::refresh_form(session, &config.server, config.platform);
    let epoch = model.epoch;
    post_token(model, &form, move |reply| Event::Renewed(epoch, reply))
}

/// The token endpoint answered a renewal.
pub(crate) fn renewed(model: &mut Model, epoch: u64, reply: Reply) -> Command<Effect, Event> {
    // An earlier session's renewal: its tokens must not replace the current account's
    if epoch != model.epoch || !model.auth.refreshing {
        return Command::done();
    }
    model.auth.refreshing = false;
    let waiting = std::mem::take(&mut model.auth.waiting);
    if model.phase != Phase::SignedIn {
        return Command::done();
    }
    match reply {
        Reply::Ok { body, .. } => {
            let Some(answer) = Reply::json::<crate::api::TokenAnswer>(&body) else {
                return session::expired(model);
            };
            let Some(old) = model.auth.session.take() else {
                return session::expired(model);
            };
            let session = Session {
                access_token: answer.access_token,
                refresh_token: answer.refresh_token.unwrap_or(old.refresh_token),
            };
            model.auth.session = Some(session.clone());
            model.auth.generation += 1;
            let generation = model.auth.generation;
            let resend = waiting.into_iter().map(|call| {
                request(
                    model,
                    Sent {
                        call,
                        epoch,
                        generation,
                        retried: true,
                    },
                )
            });
            Command::all(resend.collect::<Vec<_>>()).and(session::save_session(session))
        }
        // No network: each waiting request is answered as offline
        Reply::Offline => answer_waiting(model, epoch, waiting, &Reply::Offline),
        // `invalid_grant`, 401, or anything else: the refresh token is no longer good
        Reply::Unauthorized | Reply::Refused { .. } | Reply::NotModified => {
            // Busy: each waiting request is answered as refused, its screen clears its state
            if matches!(&reply, Reply::Refused { status, .. } if *status == 429 || *status >= 500) {
                model.list.notice = Some(Notice::Busy);
                return answer_waiting(model, epoch, waiting, &reply);
            }
            session::expired(model)
        }
    }
}

/// Answers each request that waited for a renewal with `reply`, without sending it again.
fn answer_waiting(
    model: &mut Model,
    epoch: u64,
    waiting: Vec<Call>,
    reply: &Reply,
) -> Command<Effect, Event> {
    let answers = waiting.into_iter().map(|call| {
        answered(
            model,
            Sent {
                call,
                epoch,
                generation: model.auth.generation,
                retried: true,
            },
            reply.clone(),
        )
    });
    let answers: Vec<_> = answers.collect();
    Command::all(answers).and(render())
}
