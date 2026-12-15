//! The Crux core: one screen, "recipe list". No I/O here, only effect requests.

use crux_core::{
    App, Command,
    macros::effect,
    render::{RenderOperation, render},
};
use crux_http::{Http as HttpCmd, Url, protocol::HttpRequest};
use facet::Facet;
use serde::{Deserialize, Serialize};

use crate::cache::{CacheOp, CacheOutput};

type Http = HttpCmd<Effect, Event>;

/// The DTO, written by hand (ADR 2). Same JSON as the future `/v1/recipes`.
#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RecipeSummary {
    pub id: i64,
    pub title: String,
    pub ingredient_count: u32,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct OpenRequest {
    /// `http://localhost:8787` on the iOS simulator, `http://10.0.2.2:8787` on the emulator.
    pub base_url: String,
    /// Asks the fake server to wait, to test a late response.
    pub delay_ms: u32,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[repr(C)]
pub enum Event {
    // from the shell
    Open(OpenRequest),
    Leave,
    /// Measure: a panic inside `update`.
    Panic,

    // answers to effects, never sent by the shell
    #[serde(skip)]
    #[facet(skip)]
    CacheLoaded(u64, CacheOutput),
    #[serde(skip)]
    #[facet(skip)]
    Fetched(
        u64,
        #[facet(opaque)] crux_http::Result<crux_http::Response<Vec<RecipeSummary>>>,
    ),
    #[serde(skip)]
    #[facet(skip)]
    Stored(CacheOutput),
}

// `Render` must stay the first variant: the FFI enum in ffi.rs only has `Render`,
// and bincode encodes the variant index.
#[effect(facet_typegen)]
#[derive(Debug)]
pub enum Effect {
    Render(RenderOperation),
    Http(HttpRequest),
    Cache(CacheOp),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Source {
    #[default]
    Nothing,
    Cache,
    Server,
}

#[derive(Debug, Default)]
pub struct Model {
    screen_open: bool,
    /// Bumped on each Open and Leave; an answer from an older generation is stale.
    generation: u64,
    loading: bool,
    offline: bool,
    source: Source,
    recipes: Vec<RecipeSummary>,
    stale_ignored: u32,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct RecipeItemView {
    pub id: i64,
    pub title: String,
    pub subtitle: String,
}

#[derive(Facet, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct ViewModel {
    pub screen_open: bool,
    pub loading: bool,
    /// Already localised; the shells never show a raw Rust error.
    pub banner: Option<String>,
    pub source: String,
    pub items: Vec<RecipeItemView>,
    pub stale_ignored: u32,
}

#[derive(Default)]
pub struct RecipeApp;

fn recipes_url(base: &str, delay_ms: u32) -> Option<Url> {
    let mut url = Url::parse(base).ok()?.join("/v1/recipes").ok()?;
    if delay_ms > 0 {
        url.query_pairs_mut()
            .append_pair("delay_ms", &delay_ms.to_string());
    }
    Some(url)
}

impl App for RecipeApp {
    type Model = Model;
    type Event = Event;
    type ViewModel = ViewModel;
    type Effect = Effect;

    fn update(&self, event: Event, model: &mut Model) -> Command<Effect, Event> {
        match event {
            Event::Open(req) => {
                model.screen_open = true;
                model.generation += 1;
                model.loading = true;
                model.offline = false;
                let generation = model.generation;

                let cache = Command::request_from_shell(CacheOp::GetRecipes)
                    .then_send(move |out| Event::CacheLoaded(generation, out));

                // crux_http's Http::get unwraps the URL parse: validate it here first.
                let Some(url) = recipes_url(&req.base_url, req.delay_ms) else {
                    model.loading = false;
                    model.offline = true;
                    return render().and(cache);
                };
                let fetch = Http::get(url)
                    .expect_json::<Vec<RecipeSummary>>()
                    .build()
                    .then_send(move |res| Event::Fetched(generation, res));

                render().and(cache).and(fetch)
            }
            Event::Leave => {
                model.screen_open = false;
                model.generation += 1;
                model.loading = false;
                render()
            }
            Event::Panic => panic!("M0: provoked panic in update"),
            Event::CacheLoaded(generation, out) => {
                if generation != model.generation {
                    model.stale_ignored += 1;
                    return render();
                }
                // The server answer wins if it already arrived.
                if model.source != Source::Server
                    && let CacheOutput::Recipes(Some(recipes)) = out
                {
                    model.recipes = recipes;
                    model.source = Source::Cache;
                }
                render()
            }
            Event::Fetched(generation, res) => {
                if generation != model.generation || !model.screen_open {
                    model.stale_ignored += 1;
                    return render();
                }
                model.loading = false;
                match res {
                    Ok(mut response) => match response.take_body() {
                        Some(recipes) => {
                            model.offline = false;
                            model.recipes.clone_from(&recipes);
                            model.source = Source::Server;
                            let store = Command::request_from_shell(CacheOp::PutRecipes(recipes))
                                .then_send(Event::Stored);
                            render().and(store)
                        }
                        None => {
                            model.offline = true;
                            render()
                        }
                    },
                    Err(e) => {
                        tracing::warn!(error = %e, "fetch failed");
                        model.offline = true;
                        render()
                    }
                }
            }
            Event::Stored(out) => {
                if out == CacheOutput::Failed {
                    tracing::warn!("cache write failed");
                }
                Command::done()
            }
        }
    }

    fn view(&self, model: &Model) -> ViewModel {
        let banner = if model.offline {
            Some(if model.recipes.is_empty() {
                "Hors ligne, aucune recette en cache".to_string()
            } else {
                "Hors ligne : recettes du cache".to_string()
            })
        } else {
            None
        };
        let source = match model.source {
            Source::Nothing => "—",
            Source::Cache => "cache",
            Source::Server => "serveur",
        };
        ViewModel {
            screen_open: model.screen_open,
            loading: model.loading,
            banner,
            source: source.to_string(),
            items: model
                .recipes
                .iter()
                .map(|r| RecipeItemView {
                    id: r.id,
                    title: r.title.clone(),
                    subtitle: format!("{} ingrédients", r.ingredient_count),
                })
                .collect(),
            stale_ignored: model.stale_ignored,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crux_core::Core;
    use crux_http::protocol::{HttpResponse, HttpResult};

    fn tart() -> Vec<RecipeSummary> {
        vec![RecipeSummary {
            id: 42,
            title: "Tarte aux pommes".into(),
            ingredient_count: 6,
        }]
    }

    fn open() -> Event {
        Event::Open(OpenRequest {
            base_url: "http://localhost:8787".into(),
            delay_ms: 0,
        })
    }

    struct Pending {
        cache: crux_core::Request<CacheOp>,
        http: crux_core::Request<HttpRequest>,
    }

    fn open_and_take(core: &Core<RecipeApp>) -> Result<Pending, String> {
        let mut cache = None;
        let mut http = None;
        for effect in core.process_event(open()) {
            match effect {
                Effect::Cache(r) => cache = Some(r),
                Effect::Http(r) => http = Some(r),
                Effect::Render(_) => {}
            }
        }
        Ok(Pending {
            cache: cache.ok_or("no cache effect")?,
            http: http.ok_or("no http effect")?,
        })
    }

    #[test]
    fn open_asks_cache_and_server() -> Result<(), String> {
        let core: Core<RecipeApp> = Core::new();
        let p = open_and_take(&core)?;
        assert_eq!(p.cache.operation, CacheOp::GetRecipes);
        assert_eq!(p.http.operation.url, "http://localhost:8787/v1/recipes");
        assert!(core.view().loading);
        Ok(())
    }

    #[test]
    fn offline_shows_cache_with_banner() -> Result<(), String> {
        let core: Core<RecipeApp> = Core::new();
        let mut p = open_and_take(&core)?;
        core.resolve(&mut p.cache, CacheOutput::Recipes(Some(tart())))
            .map_err(|e| e.to_string())?;
        core.resolve(
            &mut p.http,
            HttpResult::Err(crux_http::HttpError::Io("no network".into())),
        )
        .map_err(|e| e.to_string())?;
        let view = core.view();
        assert_eq!(view.items.len(), 1);
        assert_eq!(view.source, "cache");
        assert_eq!(view.banner.as_deref(), Some("Hors ligne : recettes du cache"));
        Ok(())
    }

    #[test]
    fn server_answer_is_shown_and_cached() -> Result<(), String> {
        let core: Core<RecipeApp> = Core::new();
        let mut p = open_and_take(&core)?;
        let body = serde_json::to_vec(&tart()).map_err(|e| e.to_string())?;
        let effects = core
            .resolve(
                &mut p.http,
                HttpResult::Ok(HttpResponse::ok().body(body).build()),
            )
            .map_err(|e| e.to_string())?;
        let stored = effects
            .into_iter()
            .any(|e| matches!(e, Effect::Cache(r) if r.operation == CacheOp::PutRecipes(tart())));
        assert!(stored);
        assert_eq!(core.view().source, "serveur");
        Ok(())
    }

    #[test]
    fn late_answer_after_leave_is_ignored() -> Result<(), String> {
        let core: Core<RecipeApp> = Core::new();
        let mut p = open_and_take(&core)?;
        let _ = core.process_event(Event::Leave);
        let body = serde_json::to_vec(&tart()).map_err(|e| e.to_string())?;
        core.resolve(
            &mut p.http,
            HttpResult::Ok(HttpResponse::ok().body(body).build()),
        )
        .map_err(|e| e.to_string())?;
        let view = core.view();
        assert!(view.items.is_empty());
        assert_eq!(view.stale_ignored, 1);
        Ok(())
    }

    #[test]
    fn bad_base_url_goes_offline_without_panicking() {
        let core: Core<RecipeApp> = Core::new();
        let _ = core.process_event(Event::Open(OpenRequest {
            base_url: "pas une url".into(),
            delay_ms: 0,
        }));
        assert!(core.view().banner.is_some());
    }
}
