//! The list: cache first, every page of the server, offline, search.

mod common;

use app::{CacheOperation, Cached, Event};
use common::{SERVER, Shell, TestResult, entry, offline, ok_json, status};

fn names(shell: &Shell) -> Vec<String> {
    shell
        .view()
        .list
        .items
        .into_iter()
        .map(|item| item.name)
        .collect()
}

fn cached() -> Cached {
    Cached {
        recipes: vec![entry(1, "Tarte aux pommes"), entry(2, "Crêpes")],
        ..Cached::default()
    }
}

#[test]
fn the_cache_shows_first_then_every_page_of_the_server() -> TestResult {
    let mut shell = Shell::signed_in(cached())?;
    assert_eq!(names(&shell), ["Tarte aux pommes", "Crêpes"]);
    assert!(shell.view().list.loading);

    let mut first = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(
        &mut first,
        ok_json(r#"{"recipes":[{"id":3,"name":"Brioche","memo":"Levain","updated_at":"2026-12-17T08:00:00Z"}],"next_cursor":"Yz1h"}"#),
    )?;
    // Still the cache while the pages come
    assert_eq!(names(&shell), ["Tarte aux pommes", "Crêpes"]);
    let mut second = shell.take_http("GET", &format!("{SERVER}/v1/recipes?cursor=Yz1h"))?;
    shell.answer(
        &mut second,
        ok_json(r#"{"recipes":[{"id":2,"name":"Crêpes","updated_at":"2026-12-17T08:00:00Z"}],"next_cursor":null}"#),
    )?;

    assert_eq!(names(&shell), ["Brioche", "Crêpes"]);
    let view = shell.view().list;
    assert!(!view.loading);
    assert_eq!(view.items[0].memo.as_deref(), Some("Levain"));
    assert_eq!(view.banner, None);
    shell.take_cache(&CacheOperation::SaveList(vec![
        app::Entry {
            id: 3,
            name: "Brioche".into(),
            memo: Some("Levain".into()),
        },
        entry(2, "Crêpes"),
    ]))?;
    Ok(())
}

#[test]
fn offline_the_cache_stays_with_a_banner() -> TestResult {
    let mut shell = Shell::signed_in(cached())?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, offline())?;
    let view = shell.view().list;
    assert_eq!(view.items.len(), 2);
    assert_eq!(
        view.banner.as_deref(),
        Some("Hors ligne : recettes enregistrées sur le téléphone.")
    );
    assert_eq!(view.empty, None);
    Ok(())
}

#[test]
fn offline_with_an_empty_cache_says_nothing_is_saved_yet() -> TestResult {
    let mut shell = Shell::signed_in(Cached::default())?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, offline())?;
    assert_eq!(
        shell.view().list.empty.as_deref(),
        Some("Hors ligne, et rien n’est encore enregistré sur le téléphone.")
    );
    Ok(())
}

#[test]
fn no_recipe_yet_points_to_the_bot() -> TestResult {
    let mut shell = Shell::signed_in(Cached::default())?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, ok_json(r#"{"recipes":[],"next_cursor":null}"#))?;
    assert_eq!(
        shell.view().list.empty.as_deref(),
        Some("Aucune recette. Envoyez une photo de recette au bot Telegram.")
    );
    Ok(())
}

#[test]
fn a_busy_server_is_told_and_the_cache_kept() -> TestResult {
    let mut shell = Shell::signed_in(cached())?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, status(503, r#"{"type":"about:blank","title":"Service Unavailable","status":503,"detail":"busy","code":"busy"}"#))?;
    let view = shell.view().list;
    assert_eq!(view.items.len(), 2);
    assert_eq!(
        view.banner.as_deref(),
        Some("Le serveur est occupé. Réessayez dans un instant.")
    );
    Ok(())
}

#[test]
fn pages_of_an_older_refresh_are_ignored() -> TestResult {
    let mut shell = Shell::signed_in(cached())?;
    let mut old = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.send(Event::Refresh);
    let mut new = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(
        &mut new,
        ok_json(r#"{"recipes":[{"id":5,"name":"Flan","updated_at":"2026-12-17T08:00:00Z"}]}"#),
    )?;
    shell.answer(
        &mut old,
        ok_json(r#"{"recipes":[{"id":6,"name":"Vieux","updated_at":"2026-12-17T08:00:00Z"}]}"#),
    )?;
    assert_eq!(names(&shell), ["Flan"]);
    Ok(())
}

#[test]
fn typing_filters_on_the_phone_and_submitting_asks_the_server() -> TestResult {
    let mut shell = Shell::signed_in(cached())?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, offline())?;

    shell.send(Event::SetQuery("pomme".into()));
    assert_eq!(names(&shell), ["Tarte aux pommes"]);
    assert_eq!(shell.http_count(), 0);

    shell.send(Event::Search);
    assert!(shell.view().list.loading);
    let mut search = shell.take_http("GET", &format!("{SERVER}/v1/recipes?q=pomme"))?;
    shell.answer(
        &mut search,
        ok_json(r#"{"recipes":[{"id":7,"name":"Compote","updated_at":"2026-12-17T08:00:00Z"},{"id":1,"name":"Tarte aux pommes","updated_at":"2026-12-17T08:00:00Z"}]}"#),
    )?;
    // The server's results, in its order (it also searches ingredients)
    assert_eq!(names(&shell), ["Compote", "Tarte aux pommes"]);

    shell.send(Event::SetQuery("crep".into()));
    assert_eq!(names(&shell), ["Crêpes"]);
    shell.send(Event::SetQuery(String::new()));
    assert_eq!(names(&shell), ["Tarte aux pommes", "Crêpes"]);
    Ok(())
}

#[test]
fn a_search_without_network_searches_the_phone() -> TestResult {
    let mut shell = Shell::signed_in(cached())?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, offline())?;
    shell.send(Event::SetQuery("zzz".into()));
    shell.send(Event::Search);
    let mut search = shell.take_http("GET", &format!("{SERVER}/v1/recipes?q=zzz"))?;
    shell.answer(&mut search, offline())?;
    let view = shell.view().list;
    assert_eq!(
        view.banner.as_deref(),
        Some("Hors ligne : recherche dans les recettes du téléphone.")
    );
    assert_eq!(view.empty.as_deref(), Some("Aucune recette trouvée."));
    Ok(())
}

#[test]
fn the_answer_to_an_older_search_is_ignored() -> TestResult {
    let mut shell = Shell::signed_in(cached())?;
    shell.send(Event::SetQuery("pomme".into()));
    shell.send(Event::Search);
    let mut search = shell.take_http("GET", &format!("{SERVER}/v1/recipes?q=pomme"))?;
    shell.send(Event::SetQuery("crêpe".into()));
    shell.answer(
        &mut search,
        ok_json(r#"{"recipes":[{"id":7,"name":"Compote","updated_at":"2026-12-17T08:00:00Z"}]}"#),
    )?;
    assert_eq!(names(&shell), ["Crêpes"]);
    Ok(())
}
