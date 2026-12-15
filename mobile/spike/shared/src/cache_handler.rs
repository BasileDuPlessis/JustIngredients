//! Executes `Cache` effects in Rust with rusqlite, on one dedicated thread.

use std::{
    sync::{
        Weak,
        mpsc::{Sender, channel},
    },
    thread,
};

use crux_core::{Request, effects::ResolveSink};
use rusqlite::{Connection, OptionalExtension, params};

use crate::cache::{CacheOp, CacheOutput};

const KEY: &str = "recipes";

enum Job {
    /// `Routes::new` takes no arguments, so the path arrives as the first job.
    Open(String),
    Run(Request<CacheOp>),
}

pub struct CacheHandler {
    jobs: Sender<Job>,
}

impl CacheHandler {
    pub fn new<R>(sink: Weak<R>) -> Self
    where
        R: ResolveSink<CacheOp> + Send + Sync + 'static,
    {
        let (jobs, rx) = channel::<Job>();

        thread::spawn(move || {
            let mut conn = None;
            while let Ok(job) = rx.recv() {
                let mut request = match job {
                    Job::Open(path) => {
                        conn = open(&path)
                            .inspect_err(|e| tracing::error!(error = %e, %path, "cache unavailable"))
                            .ok();
                        continue;
                    }
                    Job::Run(request) => request,
                };
                let out = match &conn {
                    Some(conn) => run(conn, &request.operation),
                    None => CacheOutput::Failed,
                };
                if let Some(sink) = sink.upgrade()
                    && let Err(e) = sink.resolve_request(&mut request, out)
                {
                    tracing::error!(error = %e, "resolve cache failed");
                }
            }
        });

        Self { jobs }
    }

    pub fn open(&self, db_path: String) {
        if self.jobs.send(Job::Open(db_path)).is_err() {
            tracing::error!("cache worker is gone");
        }
    }

    pub fn process(&self, request: Request<CacheOp>) {
        if self.jobs.send(Job::Run(request)).is_err() {
            tracing::error!("cache worker is gone; request dropped");
        }
    }
}

fn open(path: &str) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE IF NOT EXISTS cache (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )?;
    Ok(conn)
}

fn run(conn: &Connection, op: &CacheOp) -> CacheOutput {
    match op {
        CacheOp::GetRecipes => {
            let found: rusqlite::Result<Option<String>> = conn
                .query_row("SELECT value FROM cache WHERE key = ?1", params![KEY], |r| {
                    r.get(0)
                })
                .optional();
            match found {
                Ok(None) => CacheOutput::Recipes(None),
                Ok(Some(json)) => match serde_json::from_str(&json) {
                    Ok(recipes) => CacheOutput::Recipes(Some(recipes)),
                    Err(e) => {
                        tracing::warn!(error = %e, "cache entry unreadable");
                        CacheOutput::Recipes(None)
                    }
                },
                Err(e) => {
                    tracing::error!(error = %e, "cache read failed");
                    CacheOutput::Failed
                }
            }
        }
        CacheOp::PutRecipes(recipes) => {
            let json = match serde_json::to_string(recipes) {
                Ok(j) => j,
                Err(e) => {
                    tracing::error!(error = %e, "cache encode failed");
                    return CacheOutput::Failed;
                }
            };
            match conn.execute(
                "INSERT OR REPLACE INTO cache (key, value) VALUES (?1, ?2)",
                params![KEY, json],
            ) {
                Ok(_) => CacheOutput::Stored,
                Err(e) => {
                    tracing::error!(error = %e, "cache write failed");
                    CacheOutput::Failed
                }
            }
        }
    }
}
