//! A recipe: cache then server, unit views and scales computed on the phone, linked recipes,
//! the screen kept on.

mod common;

use app::{CacheOperation, CacheOutput, Cached, Event, Lang, Settings, Units};
use common::{
    CREPES_JSON, SERVER, Shell, TestResult, crepes, entry, header, offline, ok_json, status,
};

const RECIPE_URL: &str = "https://ji.example/v1/recipes/42";

fn measures(shell: &Shell) -> Vec<String> {
    shell
        .view()
        .recipes
        .last()
        .map(|recipe| {
            recipe
                .ingredients
                .iter()
                .map(|ingredient| format!("{} {}", ingredient.measure, ingredient.name))
                .collect()
        })
        .unwrap_or_default()
}

/// Signed in, the list answered, the crêpes opened with `cached` in the cache.
fn opened(cached: Option<app::CachedRecipe>) -> Result<Shell, Box<dyn std::error::Error>> {
    let mut shell = Shell::signed_in(Cached {
        recipes: vec![entry(42, "Crêpes")],
        ..Cached::default()
    })?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, offline())?;
    shell.send(Event::OpenRecipe(42));
    let mut load = shell.take_cache(&CacheOperation::LoadRecipe(42))?;
    shell.answer(&mut load, CacheOutput::Recipe(cached))?;
    Ok(shell)
}

#[test]
fn a_cached_recipe_is_shown_at_once_and_checked_with_its_etag() -> TestResult {
    let mut shell = opened(Some(crepes(Some("\"e1\""))))?;
    let view = shell.view();
    assert_eq!(view.recipes.len(), 1);
    assert_eq!(view.recipes[0].title, "Crêpes");
    assert!(!view.recipes[0].loading);
    assert_eq!(
        measures(&shell),
        ["250 g farine", "50 cl lait", "3 oeufs", "1 pincée sel"]
    );

    let mut fetch = shell.take_http("GET", RECIPE_URL)?;
    assert_eq!(header(&fetch, "if-none-match"), Some("\"e1\""));
    shell.answer(&mut fetch, status(304, ""))?;
    assert_eq!(measures(&shell).len(), 4);
    assert_eq!(shell.view().recipes[0].banner, None);
    assert!(!shell.has_cache(|operation| matches!(operation, CacheOperation::SaveRecipe(_))));
    Ok(())
}

#[test]
fn a_recipe_not_cached_yet_is_read_then_saved() -> TestResult {
    let mut shell = opened(None)?;
    let view = shell.view();
    // The name from the list while it loads
    assert_eq!(view.recipes[0].title, "Crêpes");
    assert!(view.recipes[0].loading);

    let mut fetch = shell.take_http("GET", RECIPE_URL)?;
    assert_eq!(header(&fetch, "if-none-match"), None);
    shell.answer(
        &mut fetch,
        crux_http::protocol::HttpResult::Ok(
            crux_http::protocol::HttpResponse::ok()
                .header("ETag", "\"e2\"")
                .body(CREPES_JSON.as_bytes().to_vec())
                .build(),
        ),
    )?;
    assert_eq!(measures(&shell)[0], "250 g farine");
    shell.take_cache(&CacheOperation::SaveRecipe(crepes(Some("\"e2\""))))?;
    Ok(())
}

#[test]
fn offline_and_not_cached_says_so() -> TestResult {
    let mut shell = opened(None)?;
    let mut fetch = shell.take_http("GET", RECIPE_URL)?;
    shell.answer(&mut fetch, offline())?;
    let view = shell.view();
    assert!(!view.recipes[0].loading);
    assert_eq!(
        view.recipes[0].banner.as_deref(),
        Some("Hors ligne, et rien n’est encore enregistré sur le téléphone.")
    );
    Ok(())
}

/// The unit views and the scales are the phone's: no request.
#[test]
fn views_and_scales_are_computed_on_the_phone() -> TestResult {
    let mut shell = opened(Some(crepes(None)))?;
    let mut fetch = shell.take_http("GET", RECIPE_URL)?;
    shell.answer(&mut fetch, offline())?;

    shell.send(Event::SetScale("x2".into()));
    assert_eq!(
        measures(&shell),
        ["500 g farine", "1 l lait", "6 oeufs", "2 pincée sel"]
    );
    assert_eq!(shell.view().recipes[0].scale_line.as_deref(), Some("× 2"));

    shell.send(Event::SetScale("4 oeufs".into()));
    let view = shell.view();
    assert_eq!(
        view.recipes[0].scale_line.as_deref(),
        Some("× 4/3 (oeufs : 3 → 4)")
    );
    assert_eq!(measures(&shell)[2], "4 oeufs");

    shell.send(Event::SetUnits(Units::Weight));
    let view = shell.view();
    assert_eq!(view.recipes[0].units, Units::Weight);
    assert!(view.recipes[0].ingredients[1].converted, "milk in grams");

    shell.send(Event::SetScale("4 bananes".into()));
    let view = shell.view();
    assert_eq!(
        view.recipes[0].scale_error.as_deref(),
        Some("Pas de « bananes » dans la recette.")
    );
    // The last good scale stays
    assert!(view.recipes[0].scale_line.is_some());

    shell.send(Event::SetScale(String::new()));
    let view = shell.view();
    assert_eq!(view.recipes[0].scale_line, None);
    assert_eq!(view.recipes[0].scale_error, None);
    assert_eq!(shell.http_count(), 0);
    Ok(())
}

#[test]
fn the_language_of_measures_follows_the_settings() -> TestResult {
    let mut shell = opened(Some(crepes(None)))?;
    shell.send(Event::SetScale("x3".into()));
    let french = measures(&shell);
    assert_eq!(french[1], "1,5 l lait");
    shell.send(Event::SetLang(Some(Lang::En)));
    let english = measures(&shell);
    assert_eq!(english[1], "1.5 l lait");
    assert_eq!(shell.view().settings.lang, Lang::En);
    assert!(!shell.view().settings.lang_from_account);
    shell.take_cache(&CacheOperation::SaveSettings(Settings {
        lang: Some(Lang::En),
        units: None,
    }))?;
    Ok(())
}

#[test]
fn a_new_recipe_opens_in_the_default_view() -> TestResult {
    let mut shell = opened(Some(crepes(None)))?;
    shell.send(Event::LeaveRecipe);
    shell.send(Event::SetDefaultUnits(Some(Units::Weight)));
    shell.send(Event::OpenRecipe(42));
    let mut load = shell.take_cache(&CacheOperation::LoadRecipe(42))?;
    shell.answer(&mut load, CacheOutput::Recipe(Some(crepes(None))))?;
    assert_eq!(shell.view().recipes[0].units, Units::Weight);
    Ok(())
}

#[test]
fn a_deleted_recipe_says_so_and_leaves_the_list() -> TestResult {
    let mut shell = opened(Some(crepes(Some("\"e1\""))))?;
    let mut fetch = shell.take_http("GET", RECIPE_URL)?;
    shell.answer(
        &mut fetch,
        status(404, r#"{"type":"about:blank","title":"Not Found","status":404,"detail":"no such recipe","code":"not_found"}"#),
    )?;
    let view = shell.view();
    assert!(view.recipes[0].gone);
    assert_eq!(
        view.recipes[0].ingredients,
        [] as [app::view::IngredientView; 0]
    );
    assert_eq!(
        view.recipes[0].banner.as_deref(),
        Some("Cette recette a été supprimée.")
    );
    assert_eq!(view.list.items, [] as [app::view::ListItem; 0]);
    shell.take_cache(&CacheOperation::DeleteRecipe(42))?;
    Ok(())
}

#[test]
fn a_linked_recipe_opens_on_top_at_the_same_factor() -> TestResult {
    let mut shell = opened(Some(crepes(None)))?;
    shell.send(Event::SetScale("4 oeufs".into()));
    let linked = shell.view().recipes[0].linked.clone();
    assert_eq!(linked.len(), 1);
    shell.send(Event::OpenRecipe(linked[0].id));
    let view = shell.view();
    assert_eq!(view.recipes.len(), 2);
    assert_eq!(view.recipes[1].title, "Caramel");
    assert_eq!(view.recipes[1].scale_line.as_deref(), Some("× 4/3"));
    assert_eq!(view.recipes[1].scale_input, "4/3");

    // The field gives the same scale back
    shell.send(Event::SetScale("4/3".into()));
    assert_eq!(shell.view().recipes[1].scale_line.as_deref(), Some("× 4/3"));
    shell.send(Event::LeaveRecipe);
    assert_eq!(shell.view().recipes.len(), 1);
    Ok(())
}

#[test]
fn an_answer_after_leaving_is_still_cached_but_shown_nowhere() -> TestResult {
    let mut shell = opened(None)?;
    let mut fetch = shell.take_http("GET", RECIPE_URL)?;
    shell.send(Event::LeaveRecipe);
    shell.answer(&mut fetch, ok_json(CREPES_JSON))?;
    assert_eq!(shell.view().recipes, [] as [app::view::RecipeView; 0]);
    assert!(shell.has_cache(|operation| matches!(operation, CacheOperation::SaveRecipe(_))));
    Ok(())
}

#[test]
fn the_screen_stays_on_until_the_last_recipe_is_left() -> TestResult {
    let mut shell = opened(Some(crepes(None)))?;
    shell.send(Event::SetKeepAwake(true));
    assert_eq!(shell.keep_awake_asked(), Some(true));
    assert!(shell.view().recipes[0].keep_awake);
    shell.send(Event::LeaveRecipe);
    assert_eq!(shell.keep_awake_asked(), Some(false));
    assert!(!shell.view().settings.keep_awake);
    Ok(())
}

/// Pull to refresh on a recipe: asked again with its `ETag`, the indicator on until answered.
#[test]
fn pulling_a_recipe_asks_it_again() -> TestResult {
    let mut shell = opened(Some(crepes(Some("\"e1\""))))?;
    let mut first = shell.take_http("GET", RECIPE_URL)?;
    shell.answer(&mut first, status(304, ""))?;

    shell.send(Event::RefreshRecipe);
    assert!(shell.view().recipes[0].refreshing);
    assert!(!shell.view().recipes[0].loading);
    let mut again = shell.take_http("GET", RECIPE_URL)?;
    assert_eq!(header(&again, "if-none-match"), Some("\"e1\""));
    // Pulled twice: asked once
    shell.send(Event::RefreshRecipe);
    assert!(shell.take_http("GET", RECIPE_URL).is_err());
    shell.answer(&mut again, status(304, ""))?;
    assert!(!shell.view().recipes[0].refreshing);
    // Unchanged on the server: no error shown
    assert_eq!(shell.view().recipes[0].banner, None);
    Ok(())
}

/// The network back after an offline answer: the list and the open recipe are asked again.
#[test]
fn the_network_back_reloads_what_was_offline() -> TestResult {
    let mut shell = opened(None)?;
    let mut first = shell.take_http("GET", RECIPE_URL)?;
    shell.answer(&mut first, offline())?;
    assert!(shell.view().recipes[0].banner.is_some());

    shell.send(Event::Online);
    shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    let mut again = shell.take_http("GET", RECIPE_URL)?;
    shell.answer(&mut again, ok_json(CREPES_JSON))?;
    let view = shell.view();
    assert_eq!(view.recipes[0].banner, None);
    assert_eq!(view.recipes[0].title, "Crêpes");
    Ok(())
}

/// A new network while everything is online (Wi-Fi to 4G): nothing is asked.
#[test]
fn a_new_network_while_online_asks_nothing() -> TestResult {
    let mut shell = Shell::signed_in(Cached::default())?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, ok_json(r#"{"recipes":[],"next_cursor":null}"#))?;
    shell.send(Event::Online);
    assert_eq!(shell.http_count(), 0);
    Ok(())
}

/// What each answer of the server to a recipe check must show. Every status goes through
/// `crux_http` as on the phone, so a dependency that changes how it reports a status (as
/// `crux_http` 0.20.1 did for 304) fails here instead of on the phone.
#[test]
fn each_server_answer_shows_what_it_means() -> TestResult {
    #[derive(Debug, PartialEq)]
    enum Shown {
        /// The recipe, no banner
        Recipe,
        /// The recipe kept, with a banner
        RecipeAndBanner,
        /// Deleted on the server
        Gone,
    }
    let problem = |status: u16| {
        format!(r#"{{"type":"about:blank","title":"x","status":{status},"detail":"x","code":"x"}}"#)
    };
    let cases = [
        ("200", ok_json(CREPES_JSON), Shown::Recipe),
        ("304", status(304, ""), Shown::Recipe),
        ("400", status(400, &problem(400)), Shown::RecipeAndBanner),
        ("404", status(404, &problem(404)), Shown::Gone),
        ("429", status(429, &problem(429)), Shown::RecipeAndBanner),
        ("500", status(500, ""), Shown::RecipeAndBanner),
        ("503", status(503, &problem(503)), Shown::RecipeAndBanner),
        ("offline", offline(), Shown::RecipeAndBanner),
    ];
    for (name, answer, expected) in cases {
        let mut shell = opened(Some(crepes(Some("\"e1\""))))?;
        let mut fetch = shell.take_http("GET", RECIPE_URL)?;
        shell.answer(&mut fetch, answer)?;
        let view = shell.view();
        let recipe = &view.recipes[0];
        let shown = if recipe.gone {
            Shown::Gone
        } else if measures(&shell).len() == 4 && recipe.banner.is_none() {
            Shown::Recipe
        } else if measures(&shell).len() == 4 {
            Shown::RecipeAndBanner
        } else {
            return Err(format!("{name}: the recipe is no longer shown").into());
        };
        assert_eq!(shown, expected, "answer {name}, banner {:?}", recipe.banner);
        assert!(
            !recipe.loading && !recipe.refreshing,
            "answer {name}: still loading"
        );
    }
    Ok(())
}
