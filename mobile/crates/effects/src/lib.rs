//! Rust executors plugged into the effect router of `shared` (plan §6): `Http` with reqwest
//! (bearer token, refresh on 401, 10 s timeout, retries on 429/503) and `Cache` with rusqlite
//! (numbered migrations). Empty until M6; the crate exists so that the workspace layout and
//! the CI are final from M1.
