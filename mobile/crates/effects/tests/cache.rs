//! The cache contract of `app::ops::CacheOperation`, on a real SQLite file.

use std::{sync::mpsc, time::Duration};

use app::{
    CacheOperation, CacheOutput, Cached, CachedIngredient, CachedRecipe, Entry, Lang, Profile,
    Settings, Units,
};
use effects::{
    Cache,
    cache::{FILE, Store},
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn entry(id: i64) -> Entry {
    Entry {
        id,
        name: format!("Recette {id}"),
        memo: (id % 2 == 0).then(|| "mémo".to_string()),
    }
}

fn recipe(id: i64) -> CachedRecipe {
    CachedRecipe {
        id,
        name: Some(format!("Recette {id}")),
        memo: None,
        english_recipe: false,
        ingredients: vec![CachedIngredient {
            name: "farine".into(),
            quantity: Some(250.0),
            unit: Some("g".into()),
        }],
        linked: vec![entry(id + 1)],
        etag: Some("\"v1\"".into()),
    }
}

fn loaded(store: &mut Store) -> Option<Cached> {
    match store.run(CacheOperation::Load) {
        CacheOutput::Loaded(cached) => Some(cached),
        _ => None,
    }
}

#[test]
fn an_empty_cache_loads_as_empty() -> TestResult {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(Some(dir.path()));
    assert_eq!(loaded(&mut store), Some(Cached::default()));
    assert_eq!(
        store.run(CacheOperation::LoadRecipe(1)),
        CacheOutput::Recipe(None)
    );
    Ok(())
}

#[test]
fn what_is_saved_is_loaded_again_after_a_restart() -> TestResult {
    let dir = tempfile::tempdir()?;
    let profile = Profile {
        lang: Lang::En,
        units: Units::Us,
    };
    let settings = Settings {
        lang: Some(Lang::Fr),
        units: None,
    };
    {
        let mut store = Store::open(Some(dir.path()));
        assert_eq!(
            store.run(CacheOperation::SaveProfile(profile)),
            CacheOutput::Done
        );
        assert_eq!(
            store.run(CacheOperation::SaveSettings(settings)),
            CacheOutput::Done
        );
        let list = vec![entry(3), entry(1), entry(2)];
        assert_eq!(store.run(CacheOperation::SaveList(list)), CacheOutput::Done);
        assert_eq!(
            store.run(CacheOperation::SaveRecipe(recipe(1))),
            CacheOutput::Done
        );
    }
    let mut store = Store::open(Some(dir.path()));
    assert_eq!(
        loaded(&mut store),
        Some(Cached {
            profile: Some(profile),
            settings,
            // In the server's order, not the ids'
            recipes: vec![entry(3), entry(1), entry(2)],
        })
    );
    assert_eq!(
        store.run(CacheOperation::LoadRecipe(1)),
        CacheOutput::Recipe(Some(recipe(1)))
    );
    Ok(())
}

#[test]
fn a_recipe_saved_again_replaces_the_old_one() -> TestResult {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(Some(dir.path()));
    store.run(CacheOperation::SaveList(vec![entry(1)]));
    store.run(CacheOperation::SaveRecipe(recipe(1)));
    let newer = CachedRecipe {
        etag: Some("\"v2\"".into()),
        ..recipe(1)
    };
    store.run(CacheOperation::SaveRecipe(newer.clone()));
    assert_eq!(
        store.run(CacheOperation::LoadRecipe(1)),
        CacheOutput::Recipe(Some(newer))
    );
    assert_eq!(
        store.run(CacheOperation::DeleteRecipe(1)),
        CacheOutput::Done
    );
    assert_eq!(
        store.run(CacheOperation::LoadRecipe(1)),
        CacheOutput::Recipe(None)
    );
    Ok(())
}

#[test]
fn a_new_list_drops_the_recipes_no_longer_in_it() -> TestResult {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(Some(dir.path()));
    store.run(CacheOperation::SaveList(vec![entry(1), entry(2)]));
    store.run(CacheOperation::SaveRecipe(recipe(1)));
    store.run(CacheOperation::SaveRecipe(recipe(2)));
    store.run(CacheOperation::SaveList(vec![entry(2), entry(4)]));
    assert_eq!(
        store.run(CacheOperation::LoadRecipe(1)),
        CacheOutput::Recipe(None)
    );
    assert_eq!(
        store.run(CacheOperation::LoadRecipe(2)),
        CacheOutput::Recipe(Some(recipe(2)))
    );
    assert_eq!(
        loaded(&mut store).map(|cached| cached.recipes),
        Some(vec![entry(2), entry(4)])
    );
    Ok(())
}

#[test]
fn clear_forgets_everything() -> TestResult {
    let dir = tempfile::tempdir()?;
    let mut store = Store::open(Some(dir.path()));
    store.run(CacheOperation::SaveProfile(Profile::default()));
    store.run(CacheOperation::SaveSettings(Settings {
        lang: Some(Lang::En),
        units: Some(Units::Weight),
    }));
    store.run(CacheOperation::SaveList(vec![entry(1)]));
    store.run(CacheOperation::SaveRecipe(recipe(1)));
    assert_eq!(store.run(CacheOperation::Clear), CacheOutput::Done);
    assert_eq!(loaded(&mut store), Some(Cached::default()));
    assert_eq!(
        store.run(CacheOperation::LoadRecipe(1)),
        CacheOutput::Recipe(None)
    );
    Ok(())
}

#[test]
fn a_file_that_is_not_a_database_is_made_again() -> TestResult {
    let dir = tempfile::tempdir()?;
    std::fs::write(
        dir.path().join(FILE),
        b"not sqlite, not at all, just some bytes......",
    )?;
    let mut store = Store::open(Some(dir.path()));
    assert_eq!(loaded(&mut store), Some(Cached::default()));
    store.run(CacheOperation::SaveList(vec![entry(1)]));
    let mut again = Store::open(Some(dir.path()));
    assert_eq!(
        loaded(&mut again).map(|cached| cached.recipes),
        Some(vec![entry(1)])
    );
    Ok(())
}

#[test]
fn a_directory_that_cannot_hold_the_file_leaves_the_cache_in_memory() -> TestResult {
    let dir = tempfile::tempdir()?;
    let missing = dir.path().join("missing").join("deeper");
    let mut store = Store::open(Some(&missing));
    assert_eq!(
        store.run(CacheOperation::SaveList(vec![entry(1)])),
        CacheOutput::Done
    );
    assert_eq!(
        loaded(&mut store).map(|cached| cached.recipes),
        Some(vec![entry(1)])
    );
    Ok(())
}

#[test]
fn a_cache_from_a_newer_app_is_made_again() -> TestResult {
    let dir = tempfile::tempdir()?;
    {
        let connection = rusqlite::Connection::open(dir.path().join(FILE))?;
        connection.pragma_update(None, "user_version", 99)?;
    }
    let mut store = Store::open(Some(dir.path()));
    assert_eq!(loaded(&mut store), Some(Cached::default()));
    Ok(())
}

#[test]
fn a_row_that_no_longer_decodes_is_a_missing_one() -> TestResult {
    let dir = tempfile::tempdir()?;
    {
        let mut store = Store::open(Some(dir.path()));
        store.run(CacheOperation::SaveList(vec![entry(1)]));
        store.run(CacheOperation::SaveProfile(Profile::default()));
    }
    {
        let connection = rusqlite::Connection::open(dir.path().join(FILE))?;
        connection.execute(
            "INSERT INTO recipes (id, data) VALUES (1, '{\"old\": 1}')",
            [],
        )?;
        connection.execute("UPDATE meta SET value = '[]' WHERE key = 'profile'", [])?;
    }
    let mut store = Store::open(Some(dir.path()));
    assert_eq!(
        store.run(CacheOperation::LoadRecipe(1)),
        CacheOutput::Recipe(None)
    );
    assert_eq!(loaded(&mut store).and_then(|cached| cached.profile), None);
    Ok(())
}

/// The contract of M6: a `Clear` asked before a `SaveList` is done before it, whatever the
/// threads.
#[test]
fn the_queue_runs_the_operations_in_the_order_asked() -> TestResult {
    let dir = tempfile::tempdir()?;
    let cache = Cache::open(Some(dir.path().to_path_buf()));
    let (tx, rx) = mpsc::channel();
    let ops = [
        CacheOperation::SaveList(vec![entry(1)]),
        CacheOperation::SaveRecipe(recipe(1)),
        CacheOperation::Clear,
        CacheOperation::SaveList(vec![entry(2)]),
        CacheOperation::Load,
        CacheOperation::LoadRecipe(1),
    ];
    for (n, op) in ops.into_iter().enumerate() {
        let tx = tx.clone();
        cache.send(op, move |output| {
            let _ = tx.send((n, output));
        });
    }
    let answers: Vec<_> = (0..6)
        .map(|_| rx.recv_timeout(Duration::from_secs(5)))
        .collect::<Result<_, _>>()?;
    let order: Vec<_> = answers.iter().map(|(n, _)| *n).collect();
    assert_eq!(order, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(
        answers[4].1,
        CacheOutput::Loaded(Cached {
            recipes: vec![entry(2)],
            ..Cached::default()
        })
    );
    assert_eq!(answers[5].1, CacheOutput::Recipe(None));
    Ok(())
}

#[test]
fn an_in_memory_cache_works_for_the_session() -> TestResult {
    let cache = Cache::open(None);
    let (tx, rx) = mpsc::channel();
    let tx2 = tx.clone();
    cache.send(CacheOperation::SaveList(vec![entry(7)]), move |out| {
        let _ = tx2.send(out);
    });
    cache.send(CacheOperation::Load, move |out| {
        let _ = tx.send(out);
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(5))?, CacheOutput::Done);
    assert!(matches!(
        rx.recv_timeout(Duration::from_secs(5))?,
        CacheOutput::Loaded(cached) if cached.recipes == vec![entry(7)]
    ));
    Ok(())
}
