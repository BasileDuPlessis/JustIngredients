//! The list of recipes: the cache first, then every page of the server; the search, on the
//! server when submitted, and on the phone while typing or offline.

use crux_core::{Command, render::render};
use domain::text::{fold, query_words, singular};

use crate::api::{self, Reply};
use crate::model::{Call, Model, Phase};
use crate::ops::{CacheOperation, CacheOutput, Entry};
use crate::texts::Notice;
use crate::{Effect, Event, http};

/// At 100 recipes a page: 5,000 recipes. A server that never ends its pages is stopped there.
const MAX_PAGES: u32 = 50;

pub(crate) fn refresh(model: &mut Model) -> Command<Effect, Event> {
    if model.phase != Phase::SignedIn {
        return Command::done();
    }
    let list = &mut model.list;
    list.generation += 1;
    list.incoming.clear();
    list.loading = true;
    list.notice = None;
    let call = Call::Page {
        generation: list.generation,
        cursor: None,
        number: 1,
    };
    render().and(http::send(model, call))
}

fn entries(page: api::RecipeList) -> (Vec<Entry>, Option<String>) {
    let entries = page
        .recipes
        .into_iter()
        .map(|entry| Entry {
            id: entry.id,
            name: entry.name,
            memo: entry.memo,
        })
        .collect();
    (entries, page.next_cursor)
}

fn refused(status: u16) -> Notice {
    if status == 429 || status >= 500 {
        Notice::Busy
    } else {
        Notice::Failed
    }
}

pub(crate) fn page_answered(
    model: &mut Model,
    generation: u64,
    number: u32,
    reply: Reply,
) -> Command<Effect, Event> {
    if generation != model.list.generation {
        return Command::done();
    }
    let list = &mut model.list;
    match reply {
        Reply::Ok { body, .. } => {
            let Some(page) = Reply::json::<api::RecipeList>(&body) else {
                list.loading = false;
                list.notice = Some(Notice::Failed);
                return render();
            };
            let (entries, next) = entries(page);
            list.incoming.extend(entries);
            if let Some(cursor) = next
                && number < MAX_PAGES
            {
                let call = Call::Page {
                    generation,
                    cursor: Some(cursor),
                    number: number + 1,
                };
                return http::send(model, call);
            }
            list.entries = std::mem::take(&mut list.incoming);
            list.loading = false;
            list.fresh = true;
            list.offline = false;
            render().and(
                Command::request_from_shell(CacheOperation::SaveList(list.entries.clone()))
                    .then_send(|output| Event::Written(output == CacheOutput::Done)),
            )
        }
        Reply::Offline => {
            list.loading = false;
            list.offline = true;
            render()
        }
        Reply::Refused { status, .. } => {
            list.loading = false;
            list.notice = Some(refused(status));
            render()
        }
        Reply::NotModified | Reply::Unauthorized => {
            list.loading = false;
            render()
        }
    }
}

pub(crate) fn set_query(model: &mut Model, query: String) -> Command<Effect, Event> {
    let list = &mut model.list;
    list.query = query;
    list.searched_offline = false;
    if list
        .searching
        .as_deref()
        .is_some_and(|asked| asked != list.query.trim())
    {
        list.searching = None;
    }
    render()
}

pub(crate) fn search(model: &mut Model) -> Command<Effect, Event> {
    let query = model.list.query.trim().to_string();
    if query_words(&query).is_empty() || model.phase != Phase::SignedIn {
        return Command::done();
    }
    if model
        .list
        .found
        .as_ref()
        .is_some_and(|(asked, _)| *asked == query)
    {
        return Command::done();
    }
    model.list.searching = Some(query.clone());
    render().and(http::send(model, Call::Search { query }))
}

pub(crate) fn search_answered(
    model: &mut Model,
    query: &str,
    reply: Reply,
) -> Command<Effect, Event> {
    let list = &mut model.list;
    if list.query.trim() != query {
        return Command::done();
    }
    list.searching = None;
    match reply {
        Reply::Ok { body, .. } => match Reply::json::<api::RecipeList>(&body) {
            Some(page) => {
                list.found = Some((query.to_string(), entries(page).0));
                list.offline = false;
            }
            None => list.notice = Some(Notice::Failed),
        },
        Reply::Offline => list.searched_offline = true,
        Reply::Refused { status, .. } => list.notice = Some(refused(status)),
        Reply::NotModified | Reply::Unauthorized => {}
    }
    render()
}

/// The entries `query` finds on the phone: each of its words starts a word of the name or the
/// memo, case, accents and plurals ignored (`domain::text`). Close to the server's search,
/// without its ranking nor its ingredients.
pub(crate) fn matches(entries: &[Entry], query: &str) -> Vec<Entry> {
    let wanted = query_words(query);
    if wanted.is_empty() {
        return entries.to_vec();
    }
    entries
        .iter()
        .filter(|entry| {
            let text = format!(
                "{} {}",
                entry.name,
                entry.memo.as_deref().unwrap_or_default()
            );
            let words: Vec<String> = fold(&text).split_whitespace().map(singular).collect();
            wanted.iter().all(|word| {
                words
                    .iter()
                    .any(|candidate| candidate.starts_with(word.as_str()))
            })
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, name: &str, memo: Option<&str>) -> Entry {
        Entry {
            id,
            name: name.into(),
            memo: memo.map(str::to_string),
        }
    }

    #[test]
    fn the_phone_finds_by_the_start_of_words_accents_and_plurals_ignored() {
        let entries = [
            entry(1, "Tarte aux pommes", None),
            entry(2, "Crème brûlée", Some("Recette de mamie")),
            entry(3, "Gâteaux au chocolat", None),
        ];
        let ids = |query: &str| -> Vec<i64> {
            matches(&entries, query)
                .iter()
                .map(|entry| entry.id)
                .collect()
        };
        assert_eq!(ids("pomme"), [1]);
        assert_eq!(ids("tar pom"), [1]);
        assert_eq!(ids("creme"), [2]);
        assert_eq!(ids("mamie"), [2]);
        assert_eq!(ids("gateau"), [3]);
        assert_eq!(ids("tarte chocolat"), Vec::<i64>::new());
        assert_eq!(ids("  "), [1, 2, 3]);
    }
}
