//! `Cache`: the phone's copy of the account (profile, settings, list, opened recipes), in
//! SQLite, so the app shows something at once and works offline.
//!
//! The contract (`app::ops::CacheOperation`): operations run **one after the other, in the
//! order asked**. One thread owns the connection and takes them from a queue.
//!
//! Only a cache: everything in it can be fetched again. A file that does not open or does not
//! migrate is deleted and made again; if that fails too, the cache lives in memory until the
//! app closes. Rows that no longer decode are dropped as missing.

use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};

use app::{CacheOperation, CacheOutput, Cached, CachedRecipe, Entry, Profile, Settings};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// The file, in the directory the app gives (its own, not backed up).
pub const FILE: &str = "cache.sqlite3";

/// Numbered migrations: `PRAGMA user_version` is the number of those applied. Never edit one
/// that has shipped; add the next.
const MIGRATIONS: &[&str] = &["
    CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
    CREATE TABLE entries (
        position INTEGER PRIMARY KEY,
        id INTEGER NOT NULL,
        name TEXT NOT NULL,
        memo TEXT
    ) STRICT;
    CREATE TABLE recipes (id INTEGER PRIMARY KEY, data TEXT NOT NULL) STRICT;
"];

type Done = Box<dyn FnOnce(CacheOutput) + Send>;

pub struct Cache {
    jobs: mpsc::Sender<(CacheOperation, Done)>,
}

impl Cache {
    /// The cache in `dir`, or in memory if `dir` is `None`.
    #[must_use]
    pub fn open(dir: Option<PathBuf>) -> Self {
        let (jobs, queue) = mpsc::channel::<(CacheOperation, Done)>();
        let spawned = std::thread::Builder::new()
            .name("ji-cache".into())
            .spawn(move || {
                let mut store = Store::open(dir.as_deref());
                // Ends when the core, holding the sender, goes away
                while let Ok((operation, done)) = queue.recv() {
                    done(store.run(operation));
                }
            });
        if let Err(error) = spawned {
            // `send` then answers `Failed`
            tracing::error!(%error, "the cache thread could not start");
        }
        Self { jobs }
    }

    /// Queues `operation`; `done` gets its output on the cache thread.
    pub fn send(&self, operation: CacheOperation, done: impl FnOnce(CacheOutput) + Send + 'static) {
        if let Err(mpsc::SendError((_, done))) = self.jobs.send((operation, Box::new(done))) {
            tracing::error!("the cache thread is gone");
            done(CacheOutput::Failed);
        }
    }
}

/// The connection and the operations, without the thread.
pub struct Store {
    connection: Option<Connection>,
}

impl Store {
    #[must_use]
    pub fn open(dir: Option<&Path>) -> Self {
        let connection = dir
            .map(|dir| dir.join(FILE))
            .and_then(|path| {
                open_file(&path)
                    .or_else(|error| {
                        tracing::warn!(%error, "the cache is made again");
                        remove(&path);
                        open_file(&path)
                    })
                    .inspect_err(|error| tracing::error!(%error, "the cache stays in memory"))
                    .ok()
            })
            .or_else(|| {
                let mut connection = Connection::open_in_memory().ok()?;
                migrate(&mut connection)
                    .inspect_err(|error| tracing::error!(%error, "no cache at all"))
                    .ok()?;
                Some(connection)
            });
        Self { connection }
    }

    /// `Failed` (logged) on any storage error.
    pub fn run(&mut self, operation: CacheOperation) -> CacheOutput {
        let Some(connection) = self.connection.as_mut() else {
            return CacheOutput::Failed;
        };
        run(connection, operation).unwrap_or_else(|error| {
            tracing::error!(%error, "a cache operation failed");
            CacheOutput::Failed
        })
    }
}

fn open_file(path: &Path) -> rusqlite::Result<Connection> {
    let mut connection = Connection::open(path)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    // Deleted rows are overwritten, not left in free pages: nothing of a signed-out account
    // stays readable in the file
    connection.pragma_update(None, "secure_delete", "ON")?;
    migrate(&mut connection)?;
    Ok(connection)
}

fn remove(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut file = path.as_os_str().to_owned();
        file.push(suffix);
        let _ = std::fs::remove_file(file);
    }
}

fn migrate(connection: &mut Connection) -> rusqlite::Result<()> {
    let applied: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let Ok(applied) = usize::try_from(applied) else {
        return Err(rusqlite::Error::InvalidQuery);
    };
    if applied > MIGRATIONS.len() {
        // Written by a newer app (a downgrade): made again
        return Err(rusqlite::Error::InvalidQuery);
    }
    for (number, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
        let tx = connection.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(
            None,
            "user_version",
            i64::try_from(number + 1).unwrap_or(i64::MAX),
        )?;
        tx.commit()?;
    }
    Ok(())
}

fn run(connection: &mut Connection, operation: CacheOperation) -> rusqlite::Result<CacheOutput> {
    match operation {
        CacheOperation::Load => load(connection).map(CacheOutput::Loaded),
        CacheOperation::SaveProfile(profile) => {
            set_meta(connection, "profile", &profile).map(|()| CacheOutput::Done)
        }
        CacheOperation::SaveSettings(settings) => {
            set_meta(connection, "settings", &settings).map(|()| CacheOutput::Done)
        }
        CacheOperation::SaveList(entries) => {
            let tx = connection.transaction()?;
            save_list(&tx, &entries)?;
            tx.commit()?;
            Ok(CacheOutput::Done)
        }
        CacheOperation::LoadRecipe(id) => load_recipe(connection, id).map(CacheOutput::Recipe),
        CacheOperation::SaveRecipe(recipe) => {
            let Ok(data) = serde_json::to_string(&recipe) else {
                return Ok(CacheOutput::Failed);
            };
            connection.execute(
                "INSERT INTO recipes (id, data) VALUES (?1, ?2)
                 ON CONFLICT (id) DO UPDATE SET data = excluded.data",
                params![recipe.id, data],
            )?;
            Ok(CacheOutput::Done)
        }
        CacheOperation::DeleteRecipe(id) => {
            connection.execute("DELETE FROM recipes WHERE id = ?1", [id])?;
            Ok(CacheOutput::Done)
        }
        CacheOperation::Clear => {
            connection.execute_batch(
                "BEGIN; DELETE FROM meta; DELETE FROM entries; DELETE FROM recipes; COMMIT;",
            )?;
            // The WAL still holds the old pages until a checkpoint: copied back and emptied now
            connection.pragma_update(None, "wal_checkpoint", "TRUNCATE")?;
            Ok(CacheOutput::Done)
        }
    }
}

fn load(connection: &Connection) -> rusqlite::Result<Cached> {
    let profile: Option<Profile> = meta(connection, "profile")?;
    let settings: Option<Settings> = meta(connection, "settings")?;
    let mut statement =
        connection.prepare("SELECT id, name, memo FROM entries ORDER BY position")?;
    let recipes = statement
        .query_map([], |row| {
            Ok(Entry {
                id: row.get(0)?,
                name: row.get(1)?,
                memo: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Cached {
        profile,
        settings: settings.unwrap_or_default(),
        recipes,
    })
}

/// `None` if missing or no longer decoding.
fn meta<T: serde::de::DeserializeOwned>(
    connection: &Connection,
    key: &str,
) -> rusqlite::Result<Option<T>> {
    let value: Option<String> = connection
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(value.and_then(|value| {
        serde_json::from_str(&value)
            .inspect_err(|error| tracing::warn!(key, %error, "a cached value is dropped"))
            .ok()
    }))
}

fn set_meta(
    connection: &Connection,
    key: &str,
    value: &impl serde::Serialize,
) -> rusqlite::Result<()> {
    let Ok(value) = serde_json::to_string(value) else {
        return Err(rusqlite::Error::InvalidQuery);
    };
    connection.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn save_list(tx: &Transaction<'_>, entries: &[Entry]) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM entries", [])?;
    let mut insert =
        tx.prepare("INSERT INTO entries (position, id, name, memo) VALUES (?1, ?2, ?3, ?4)")?;
    for (position, entry) in (0_i64..).zip(entries) {
        insert.execute(params![position, entry.id, entry.name, entry.memo])?;
    }
    tx.execute(
        "DELETE FROM recipes WHERE id NOT IN (SELECT id FROM entries)",
        [],
    )?;
    Ok(())
}

fn load_recipe(connection: &Connection, id: i64) -> rusqlite::Result<Option<CachedRecipe>> {
    let data: Option<String> = connection
        .query_row("SELECT data FROM recipes WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    let Some(data) = data else {
        return Ok(None);
    };
    match serde_json::from_str(&data) {
        Ok(recipe) => Ok(Some(recipe)),
        Err(error) => {
            tracing::warn!(id, %error, "a cached recipe is dropped");
            connection.execute("DELETE FROM recipes WHERE id = ?1", [id])?;
            Ok(None)
        }
    }
}
