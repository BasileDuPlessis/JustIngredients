//! Drives the core as a shell would, answering its effects by hand: no network, no storage, no
//! simulator.

#![allow(dead_code)] // each test file uses part of it

use app::{
    BrowserOperation, CacheOperation, CacheOutput, Cached, CachedIngredient, CachedRecipe, Effect,
    Entry, Event, JustIngredients, Platform, RandomOperation, SecureStoreOperation,
    SecureStoreOutput, Session, StartConfig, ViewModel,
};
use crux_core::{Core, Request, capability::Operation};
use crux_http::protocol::{HttpRequest, HttpResponse, HttpResult};

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

pub const SERVER: &str = "https://ji.example";

pub struct Shell {
    pub core: Core<JustIngredients>,
    /// Effects asked and not answered yet (renders left out).
    pub pending: Vec<Effect>,
}

impl Shell {
    pub fn new() -> Self {
        Self {
            core: Core::new(),
            pending: Vec::new(),
        }
    }

    pub fn view(&self) -> ViewModel {
        self.core.view()
    }

    fn keep(&mut self, effects: Vec<Effect>) {
        self.pending.extend(
            effects
                .into_iter()
                .filter(|effect| !matches!(effect, Effect::Render(_))),
        );
    }

    pub fn send(&mut self, event: Event) {
        let effects = self.core.process_event(event);
        self.keep(effects);
    }

    pub fn answer<Op: Operation>(
        &mut self,
        request: &mut Request<Op>,
        output: Op::Output,
    ) -> Result<(), String> {
        let effects = self
            .core
            .resolve(request, output)
            .map_err(|error| error.to_string())?;
        self.keep(effects);
        Ok(())
    }

    /// Takes the first pending effect `pick` accepts.
    fn take<T>(
        &mut self,
        what: &str,
        pick: impl Fn(&Effect) -> bool,
        unwrap: impl FnOnce(Effect) -> Option<T>,
    ) -> Result<T, String> {
        let index = self
            .pending
            .iter()
            .position(pick)
            .ok_or_else(|| format!("no {what} among {:?}", self.pending))?;
        unwrap(self.pending.remove(index)).ok_or_else(|| format!("not a {what}"))
    }

    pub fn take_http(&mut self, method: &str, url: &str) -> Result<Request<HttpRequest>, String> {
        self.take(
            &format!("{method} {url}"),
            |effect| matches!(effect, Effect::Http(request) if request.operation.method == method && request.operation.url == url),
            |effect| match effect {
                Effect::Http(request) => Some(request),
                _ => None,
            },
        )
    }

    pub fn take_cache(
        &mut self,
        operation: &CacheOperation,
    ) -> Result<Request<CacheOperation>, String> {
        self.take(
            &format!("{operation:?}"),
            |effect| matches!(effect, Effect::Cache(request) if request.operation == *operation),
            |effect| match effect {
                Effect::Cache(request) => Some(request),
                _ => None,
            },
        )
    }

    pub fn has_cache(&self, pick: impl Fn(&CacheOperation) -> bool) -> bool {
        self.pending
            .iter()
            .any(|effect| matches!(effect, Effect::Cache(request) if pick(&request.operation)))
    }

    pub fn take_secure(
        &mut self,
        pick: impl Fn(&SecureStoreOperation) -> bool,
    ) -> Result<Request<SecureStoreOperation>, String> {
        self.take(
            "secure store",
            |effect| matches!(effect, Effect::SecureStore(request) if pick(&request.operation)),
            |effect| match effect {
                Effect::SecureStore(request) => Some(request),
                _ => None,
            },
        )
    }

    pub fn take_random(&mut self) -> Result<Request<RandomOperation>, String> {
        self.take(
            "random",
            |effect| matches!(effect, Effect::Random(_)),
            |effect| match effect {
                Effect::Random(request) => Some(request),
                _ => None,
            },
        )
    }

    pub fn take_browser(&mut self) -> Result<Request<BrowserOperation>, String> {
        self.take(
            "browser",
            |effect| matches!(effect, Effect::Browser(_)),
            |effect| match effect {
                Effect::Browser(request) => Some(request),
                _ => None,
            },
        )
    }

    pub fn keep_awake_asked(&self) -> Option<bool> {
        self.pending.iter().rev().find_map(|effect| match effect {
            Effect::KeepAwake(request) => Some(request.operation.on),
            _ => None,
        })
    }

    pub fn http_count(&self) -> usize {
        self.pending
            .iter()
            .filter(|effect| matches!(effect, Effect::Http(_)))
            .count()
    }

    /// Launched with `session` saved and `cached` in the cache; answers both.
    pub fn launched(session: Option<Session>, cached: Cached) -> Result<Self, String> {
        let mut shell = Self::new();
        shell.send(Event::Start(StartConfig {
            server: SERVER.into(),
            platform: Platform::Ios,
            locale: "fr-FR".into(),
        }));
        let mut cache = shell.take_cache(&CacheOperation::Load)?;
        shell.answer(&mut cache, CacheOutput::Loaded(cached))?;
        let mut secure = shell.take_secure(|operation| *operation == SecureStoreOperation::Load)?;
        shell.answer(&mut secure, SecureStoreOutput::Loaded(session))?;
        Ok(shell)
    }

    /// Signed in, the account and an empty first page answered.
    pub fn signed_in(cached: Cached) -> Result<Self, String> {
        let mut shell = Self::launched(Some(session("a1", "r1")), cached)?;
        let mut me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
        shell.answer(&mut me, ok_json(r#"{"lang":"fr","unit_view":"french"}"#))?;
        Ok(shell)
    }
}

pub fn session(access: &str, refresh: &str) -> Session {
    Session {
        access_token: access.into(),
        refresh_token: refresh.into(),
    }
}

pub fn header<'a>(request: &'a Request<HttpRequest>, name: &str) -> Option<&'a str> {
    request
        .operation
        .headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case(name))
        .map(|header| header.value.as_str())
}

pub fn ok_json(body: &str) -> HttpResult {
    HttpResult::Ok(HttpResponse::ok().body(body.as_bytes().to_vec()).build())
}

pub fn status(code: u16, body: &str) -> HttpResult {
    HttpResult::Ok(
        HttpResponse::status(code)
            .body(body.as_bytes().to_vec())
            .build(),
    )
}

pub fn offline() -> HttpResult {
    HttpResult::Err(crux_http::HttpError::Io("no network".into()))
}

pub fn entry(id: i64, name: &str) -> Entry {
    Entry {
        id,
        name: name.into(),
        memo: None,
    }
}

/// Crêpes: 250 g flour, 50 cl milk, 3 eggs, a pinch of salt.
pub fn crepes(etag: Option<&str>) -> CachedRecipe {
    let line = |name: &str, quantity: Option<f64>, unit: Option<&str>| CachedIngredient {
        name: name.into(),
        quantity,
        unit: unit.map(str::to_string),
    };
    CachedRecipe {
        id: 42,
        name: Some("Crêpes".into()),
        memo: Some("Repos 1 h".into()),
        english_recipe: false,
        ingredients: vec![
            line("farine", Some(250.0), Some("g")),
            line("lait", Some(50.0), Some("cl")),
            line("oeufs", Some(3.0), None),
            line("sel", Some(1.0), Some("pincée")),
        ],
        linked: vec![entry(43, "Caramel")],
        etag: etag.map(str::to_string),
    }
}

/// `crepes` as `/v1/recipes/42` sends it.
pub const CREPES_JSON: &str = r#"{
  "id": 42, "name": "Crêpes", "memo": "Repos 1 h", "unit_view": "french", "english_recipe": false,
  "ingredients": [
    {"name": "farine", "stored": {"quantity": 250.0, "unit": "g"}, "shown": {"text": "250 g", "converted": false}},
    {"name": "lait", "stored": {"quantity": 50.0, "unit": "cl"}, "shown": {"text": "50 cl", "converted": false}},
    {"name": "oeufs", "stored": {"quantity": 3.0, "unit": null}, "shown": {"text": "3", "converted": false}},
    {"name": "sel", "stored": {"quantity": 1.0, "unit": "pincée"}, "shown": {"text": "1 pincée", "converted": false}}
  ],
  "linked": [{"id": 43, "name": "Caramel"}]
}"#;
