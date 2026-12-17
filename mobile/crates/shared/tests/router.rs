//! The router with the real executors, driven through the serialized bridge as a native shell
//! would: the shell's effects come out as bincode bytes, `Http`, `Cache` and `Random` never do.

use std::{
    net::TcpListener,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

use app::{
    BrowserOperation, BrowserOutput, CacheOperation, Entry, Event, KeepAwakeOperation, Platform,
    SecureStoreOperation, SecureStoreOutput, Session, StartConfig, view::Screen,
};
use crux_core::{
    bridge::{BincodeFfiFormat, EffectId, FfiFormat},
    render::RenderOperation,
};
use effects::{HttpConfig, cache::Store};
use serde::Deserialize;
use shared::router::{self, Options, Router};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The shell's side of the enum, as Swift and Kotlin decode it: same variants, same order.
#[allow(dead_code)] // decoded to check the layout, not all fields read
#[derive(Deserialize, Debug)]
enum ShellEffect {
    Render(RenderOperation),
    SecureStore(SecureStoreOperation),
    Browser(BrowserOperation),
    KeepAwake(KeepAwakeOperation),
}

#[derive(Deserialize, Debug)]
struct Request {
    id: EffectId,
    effect: ShellEffect,
}

struct Shell {
    router: Arc<Router>,
    effects: mpsc::Receiver<Vec<u8>>,
}

impl Shell {
    fn start(
        data_dir: Option<std::path::PathBuf>,
        server: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (tx, effects) = mpsc::channel();
        let options = Options {
            data_dir,
            http: HttpConfig {
                backoff: Duration::from_millis(10),
                timeout: Duration::from_secs(2),
                ..HttpConfig::default()
            },
        };
        let router = router::new(options, move |bytes| {
            let _ = tx.send(bytes);
        });
        let shell = Self { router, effects };
        shell.send(&Event::Start(StartConfig {
            server: server.into(),
            platform: Platform::Ios,
            locale: "fr-FR".into(),
        }))?;
        Ok(shell)
    }

    fn send(&self, event: &Event) -> TestResult {
        let mut bytes = Vec::new();
        BincodeFfiFormat::serialize(&mut bytes, event)?;
        self.router.routes.serialized.update(&bytes)?;
        Ok(())
    }

    fn resolve<T: serde::Serialize>(&self, id: EffectId, output: &T) -> TestResult {
        let mut bytes = Vec::new();
        BincodeFfiFormat::serialize(&mut bytes, output)?;
        self.router.routes.serialized.resolve(id, &bytes)?;
        Ok(())
    }

    /// The next shell effect that is not a `Render`.
    fn next(&self) -> Result<Request, Box<dyn std::error::Error>> {
        loop {
            let bytes = self.effects.recv_timeout(Duration::from_secs(10))?;
            let requests: Vec<Request> = BincodeFfiFormat::deserialize(&bytes)?;
            if let Some(request) = requests
                .into_iter()
                .find(|request| !matches!(request.effect, ShellEffect::Render(_)))
            {
                return Ok(request);
            }
        }
    }

    /// Waits, render after render, until the view says `done`.
    fn until(&self, done: impl Fn(&app::ViewModel) -> bool) -> TestResult {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(&self.router.view()) {
            let left = deadline.saturating_duration_since(Instant::now());
            self.effects.recv_timeout(left)?;
        }
        Ok(())
    }
}

/// An `https` origin where nothing listens: every request fails at once, as offline.
fn unreachable_server() -> Result<String, std::io::Error> {
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    Ok(format!("https://127.0.0.1:{port}"))
}

fn entry(id: i64, name: &str) -> Entry {
    Entry {
        id,
        name: name.into(),
        memo: None,
    }
}

#[test]
fn offline_the_cached_list_is_shown_from_the_phone() -> TestResult {
    let dir = tempfile::tempdir()?;
    {
        let mut store = Store::open(Some(dir.path()));
        store.run(CacheOperation::SaveList(vec![
            entry(2, "Crêpes"),
            entry(1, "Pain"),
        ]));
    }
    let shell = Shell::start(Some(dir.path().to_path_buf()), &unreachable_server()?)?;

    // The first effect for the shell: the saved session
    let request = shell.next()?;
    assert!(matches!(
        request.effect,
        ShellEffect::SecureStore(SecureStoreOperation::Load)
    ));
    shell.resolve(
        request.id,
        &SecureStoreOutput::Loaded(Some(Session {
            access_token: "a1".into(),
            refresh_token: "r1".into(),
        })),
    )?;

    // The cache (Rust) gives the list; `/v1` (Rust) fails: offline, the list stays
    shell.until(|view| {
        view.screen == Screen::Recipes
            && view.list.items.len() == 2
            && !view.list.loading
            && view.list.banner.is_some()
    })?;
    let view = shell.router.view();
    let names: Vec<_> = view
        .list
        .items
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    assert_eq!(names, vec!["Crêpes", "Pain"]);
    Ok(())
}

#[test]
fn sign_in_gets_its_random_bytes_from_rust_and_opens_the_browser() -> TestResult {
    let shell = Shell::start(None, &unreachable_server()?)?;
    let request = shell.next()?;
    shell.resolve(request.id, &SecureStoreOutput::Loaded(None))?;
    shell.until(|view| view.screen == Screen::SignIn)?;

    shell.send(&Event::SignIn)?;
    let request = shell.next()?;
    let ShellEffect::Browser(browser) = request.effect else {
        return Err(format!("not the browser: {request:?}").into());
    };
    assert!(browser.url.contains("/oauth/authorize?"));
    assert!(browser.url.contains("code_challenge="));
    assert!(browser.callback.ends_with("/app/callback"));

    // Cancelled: back to the sign-in screen, not busy
    shell.resolve(request.id, &BrowserOutput::Cancelled)?;
    shell.until(|view| view.screen == Screen::SignIn && !view.sign_in.busy)?;
    Ok(())
}

#[test]
fn sign_out_clears_the_cache_on_disk() -> TestResult {
    let dir = tempfile::tempdir()?;
    {
        let mut store = Store::open(Some(dir.path()));
        store.run(CacheOperation::SaveList(vec![entry(1, "Pain")]));
    }
    let shell = Shell::start(Some(dir.path().to_path_buf()), &unreachable_server()?)?;
    let request = shell.next()?;
    shell.resolve(
        request.id,
        &SecureStoreOutput::Loaded(Some(Session {
            access_token: "a1".into(),
            refresh_token: "r1".into(),
        })),
    )?;
    shell.until(|view| view.list.items.len() == 1)?;

    shell.send(&Event::SignOut)?;
    let request = shell.next()?;
    assert!(matches!(
        request.effect,
        ShellEffect::SecureStore(SecureStoreOperation::Delete)
    ));
    shell.resolve(request.id, &SecureStoreOutput::Done)?;
    shell.until(|view| view.screen == Screen::SignIn)?;
    drop(shell);

    // The cache thread may still be finishing the `Clear`: the next one queued after it
    let mut store = Store::open(Some(dir.path()));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let app::CacheOutput::Loaded(cached) = store.run(CacheOperation::Load) else {
            return Err("the cache did not load".into());
        };
        if cached.recipes.is_empty() {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("the cache was not cleared".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
