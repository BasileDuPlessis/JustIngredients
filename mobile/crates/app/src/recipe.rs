//! A recipe: the cache first, then the server (`If-None-Match`); its unit view and its scale,
//! computed on the phone with `domain`.

use crux_core::{Command, render::render};
use domain::scaling::{self, Line, Scale};

use crate::api::{self, Reply};
use crate::model::{Call, Model, Phase, Recipe};
use crate::ops::{
    CacheOperation, CacheOutput, CachedIngredient, CachedRecipe, Entry, KeepAwakeOperation, Units,
};
use crate::texts::Notice;
use crate::{Effect, Event, http};

pub(crate) fn open(model: &mut Model, id: i64) -> Command<Effect, Event> {
    if model.phase != Phase::SignedIn {
        return Command::done();
    }
    model.next_key += 1;
    let key = model.next_key;
    // A linked recipe opens at the scale of the one it is linked from, as in the bot
    let scale = model
        .stack
        .last()
        .and_then(|top| top.scale.as_ref())
        .map(|scale| Scale::factor(scale.ratio));
    let entry = known_entry(model, id);
    model.stack.push(Recipe {
        key,
        id,
        entry,
        data: None,
        loading: true,
        offline: false,
        gone: false,
        notice: None,
        units: None,
        // What the field would hold to give this scale: "2", "4/3"
        scale_input: scale
            .as_ref()
            .map(|scale| match scale.ratio.den {
                1 => scale.ratio.num.to_string(),
                _ => scale.ratio.encode(),
            })
            .unwrap_or_default(),
        scale,
        scale_error: None,
    });
    render().and(
        Command::request_from_shell(CacheOperation::LoadRecipe(id))
            .then_send(move |output| Event::RecipeRead(key, output)),
    )
}

/// What the list or the recipe on top already says of `id`: its name, until it is read.
fn known_entry(model: &Model, id: i64) -> Option<Entry> {
    let linked = model
        .stack
        .last()
        .and_then(|top| top.data.as_ref())
        .into_iter()
        .flat_map(|data| data.linked.iter());
    let found = model.list.found.iter().flat_map(|(_, found)| found.iter());
    model
        .list
        .entries
        .iter()
        .chain(found)
        .chain(linked)
        .find(|entry| entry.id == id)
        .cloned()
}

pub(crate) fn cache_read(
    model: &mut Model,
    key: u64,
    output: CacheOutput,
) -> Command<Effect, Event> {
    let Some(recipe) = model.recipe_mut(key) else {
        return Command::done();
    };
    if let CacheOutput::Recipe(Some(cached)) = output
        && recipe.data.is_none()
    {
        recipe.data = Some(cached);
    }
    let call = Call::Recipe {
        key,
        id: recipe.id,
        etag: recipe.data.as_ref().and_then(|data| data.etag.clone()),
    };
    render().and(http::send(model, call))
}

fn cached(view: api::RecipeView, etag: Option<String>) -> CachedRecipe {
    let english_recipe = view.english_recipe.unwrap_or_else(|| {
        // An older server: guessed from the names alone
        domain::unit_view::recipe_is_english(
            "",
            view.ingredients
                .iter()
                .map(|ingredient| ingredient.name.as_str()),
        )
    });
    CachedRecipe {
        id: view.id,
        name: view.name,
        memo: view.memo,
        english_recipe,
        ingredients: view
            .ingredients
            .into_iter()
            .map(|ingredient| CachedIngredient {
                name: ingredient.name,
                quantity: ingredient.stored.quantity,
                unit: ingredient.stored.unit,
            })
            .collect(),
        linked: view
            .linked
            .into_iter()
            .map(|linked| Entry {
                id: linked.id,
                name: linked.name,
                memo: None,
            })
            .collect(),
        etag,
    }
}

#[allow(clippy::needless_pass_by_value)] // `then_send` gives the output by value
fn written(output: CacheOutput) -> Event {
    Event::Written(output == CacheOutput::Done)
}

pub(crate) fn answered(
    model: &mut Model,
    key: u64,
    id: i64,
    reply: Reply,
) -> Command<Effect, Event> {
    match reply {
        Reply::Ok { body, etag } => {
            let Some(view) = Reply::json::<api::RecipeView>(&body).filter(|view| view.id == id)
            else {
                return failed(model, key, Notice::Failed);
            };
            let data = cached(view, etag);
            let save = Command::request_from_shell(CacheOperation::SaveRecipe(data.clone()))
                .then_send(written);
            // Saved even if the screen was left: it opens faster next time
            if let Some(recipe) = model.recipe_mut(key) {
                recipe.data = Some(data);
                recipe.loading = false;
                recipe.offline = false;
                recipe.notice = None;
            }
            render().and(save)
        }
        Reply::NotModified => {
            if let Some(recipe) = model.recipe_mut(key) {
                recipe.loading = false;
                recipe.offline = false;
            }
            render()
        }
        Reply::Refused { status: 404, .. } => {
            if let Some(recipe) = model.recipe_mut(key) {
                recipe.loading = false;
                recipe.gone = true;
                recipe.data = None;
            }
            model.list.entries.retain(|entry| entry.id != id);
            render()
                .and(
                    Command::request_from_shell(CacheOperation::DeleteRecipe(id))
                        .then_send(written),
                )
                .and(
                    Command::request_from_shell(CacheOperation::SaveList(
                        model.list.entries.clone(),
                    ))
                    .then_send(written),
                )
        }
        Reply::Refused { status, .. } if status == 429 || status >= 500 => {
            failed(model, key, Notice::Busy)
        }
        Reply::Offline => {
            if let Some(recipe) = model.recipe_mut(key) {
                recipe.loading = false;
                recipe.offline = true;
            }
            render()
        }
        Reply::Refused { .. } | Reply::Unauthorized => failed(model, key, Notice::Failed),
    }
}

fn failed(model: &mut Model, key: u64, notice: Notice) -> Command<Effect, Event> {
    if let Some(recipe) = model.recipe_mut(key) {
        recipe.loading = false;
        recipe.notice = Some(notice);
    }
    render()
}

/// Asks the server again for the recipe under `key` (`If-None-Match`: a 304 if unchanged).
fn reload(model: &mut Model, key: u64) -> Command<Effect, Event> {
    let Some(recipe) = model.recipe_mut(key) else {
        return Command::done();
    };
    // Already asked, or deleted on the server
    if recipe.loading || recipe.gone {
        return Command::done();
    }
    recipe.loading = true;
    recipe.notice = None;
    let call = Call::Recipe {
        key,
        id: recipe.id,
        etag: recipe.data.as_ref().and_then(|data| data.etag.clone()),
    };
    http::send(model, call)
}

/// Pull to refresh on the recipe on top.
pub(crate) fn reload_top(model: &mut Model) -> Command<Effect, Event> {
    if model.phase != Phase::SignedIn {
        return Command::done();
    }
    let Some(key) = model.stack.last().map(|recipe| recipe.key) else {
        return Command::done();
    };
    render().and(reload(model, key))
}

/// Back in the foreground or on the network: every open recipe, the one on top first.
pub(crate) fn reload_all(model: &mut Model) -> Command<Effect, Event> {
    if model.phase != Phase::SignedIn {
        return Command::done();
    }
    let keys: Vec<u64> = model.stack.iter().rev().map(|recipe| recipe.key).collect();
    let reloads: Vec<_> = keys.into_iter().map(|key| reload(model, key)).collect();
    render().and(Command::all(reloads))
}

pub(crate) fn leave(model: &mut Model) -> Command<Effect, Event> {
    if model.stack.pop().is_none() {
        return Command::done();
    }
    if model.stack.is_empty() && model.keep_awake {
        model.keep_awake = false;
        return render().and(Command::notify_shell(KeepAwakeOperation { on: false }).into());
    }
    render()
}

pub(crate) fn set_units(model: &mut Model, units: Units) -> Command<Effect, Event> {
    let Some(top) = model.stack.last_mut() else {
        return Command::done();
    };
    top.units = Some(units);
    render()
}

pub(crate) fn set_scale(model: &mut Model, text: &str) -> Command<Effect, Event> {
    let Some(top) = model.stack.last_mut() else {
        return Command::done();
    };
    top.scale_input = text.to_string();
    if text.trim().is_empty() {
        top.scale = None;
        top.scale_error = None;
        return render();
    }
    let lines: Vec<Line<'_>> = top
        .data
        .iter()
        .flat_map(|data| data.ingredients.iter())
        .map(|ingredient| Line {
            name: &ingredient.name,
            quantity: ingredient.quantity,
            unit: ingredient.unit.as_deref(),
        })
        .collect();
    match scaling::parse(text, &lines) {
        Ok(scale) => {
            top.scale = Some(scale).filter(|scale| !scale.ratio.is_one());
            top.scale_error = None;
        }
        Err(error) => top.scale_error = Some(Notice::Scale(error)),
    }
    render()
}

pub(crate) fn keep_awake(model: &mut Model, on: bool) -> Command<Effect, Event> {
    if model.keep_awake == on {
        return Command::done();
    }
    model.keep_awake = on;
    render().and(Command::notify_shell(KeepAwakeOperation { on }).into())
}
