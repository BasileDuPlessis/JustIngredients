//! Launch, sign-in, the token's renewal, sign-out and the account's deletion.

mod common;

use app::view::Screen;
use app::{
    BrowserOutput, CacheOperation, Cached, Event, Platform, SecureStoreOperation, StartConfig,
};
use common::{SERVER, Shell, TestResult, header, offline, ok_json, session, status};

const TOKENS: &str =
    r#"{"access_token":"a2","refresh_token":"r2","token_type":"Bearer","expires_in":3600}"#;

#[test]
fn without_a_saved_session_the_app_asks_to_sign_in() -> TestResult {
    let shell = Shell::launched(None, Cached::default())?;
    let view = shell.view();
    assert_eq!(view.screen, Screen::SignIn);
    assert!(!view.sign_in.busy);
    assert_eq!(view.sign_in.message, None);
    assert_eq!(shell.http_count(), 0);
    Ok(())
}

#[test]
fn a_build_with_a_wrong_server_says_so_and_asks_nothing() {
    let mut shell = Shell::new();
    shell.send(Event::Start(StartConfig {
        server: "http://ji.example".into(),
        platform: Platform::Android,
        locale: "en-GB".into(),
    }));
    assert!(shell.pending.is_empty());
    let view = shell.view();
    assert_eq!(view.screen, Screen::SignIn);
    assert_eq!(
        view.sign_in.message.as_deref(),
        Some("This build of the app is misconfigured.")
    );
}

#[test]
fn the_texts_follow_a_language_changed_while_the_app_runs() {
    let mut shell = Shell::new();
    shell.send(Event::Start(StartConfig {
        server: "http://ji.example".into(),
        platform: Platform::Ios,
        locale: "en-GB".into(),
    }));
    shell.send(Event::SetLocale("fr-CA".into()));
    assert_eq!(
        shell.view().sign_in.message.as_deref(),
        Some("Cette version de l’app est mal configurée.")
    );
    shell.send(Event::SetLocale("de-DE".into()));
    assert_eq!(
        shell.view().sign_in.message.as_deref(),
        Some("This build of the app is misconfigured.")
    );
}

/// From the button to the list: random bytes, the browser, the code traded for tokens, the
/// tokens saved, the cache of an earlier account dropped, the account and the list asked.
#[test]
fn signing_in_goes_through_the_browser_and_saves_the_tokens() -> TestResult {
    let mut shell = Shell::launched(None, Cached::default())?;
    shell.send(Event::SignIn);
    assert!(shell.view().sign_in.busy);

    let mut random = shell.take_random()?;
    assert_eq!(random.operation.bytes, 48);
    shell.answer(&mut random, vec![1; 48])?;

    let mut browser = shell.take_browser()?;
    let url = crux_http::Url::parse(&browser.operation.url)?;
    assert_eq!(url.path(), "/oauth/authorize");
    assert_eq!(browser.operation.callback, format!("{SERVER}/app/callback"));
    let state = url
        .query_pairs()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.into_owned())
        .ok_or("no state")?;
    shell.answer(
        &mut browser,
        BrowserOutput::Callback(format!(
            "{SERVER}/app/callback?code=c1&state={state}&iss=https%3A%2F%2Fji.example"
        )),
    )?;

    let mut token = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    assert_eq!(
        header(&token, "content-type"),
        Some("application/x-www-form-urlencoded")
    );
    let form = String::from_utf8(token.operation.body.clone())?;
    for part in [
        "grant_type=authorization_code",
        "code=c1",
        "code_verifier=",
        "client_id=https%3A%2F%2Fji.example%2Fapp%2Fios.json",
        "resource=https%3A%2F%2Fji.example%2Fv1",
    ] {
        assert!(form.contains(part), "{part} in {form}");
    }
    shell.answer(&mut token, ok_json(TOKENS))?;

    assert_eq!(shell.view().screen, Screen::Recipes);
    let saved =
        shell.take_secure(|operation| matches!(operation, SecureStoreOperation::Save(_)))?;
    assert_eq!(
        saved.operation,
        SecureStoreOperation::Save(session("a2", "r2"))
    );
    // The cache is cleared before anything of the new account is saved in it
    let first_cache = shell.pending.iter().find_map(|effect| match effect {
        app::Effect::Cache(request) => Some(request.operation.clone()),
        _ => None,
    });
    assert_eq!(first_cache, Some(CacheOperation::Clear));
    let me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
    assert_eq!(header(&me, "authorization"), Some("Bearer a2"));
    shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    Ok(())
}

#[test]
fn a_callback_of_another_attempt_is_refused() -> TestResult {
    let mut shell = Shell::launched(None, Cached::default())?;
    shell.send(Event::SignIn);
    let mut random = shell.take_random()?;
    shell.answer(&mut random, vec![2; 48])?;
    let mut browser = shell.take_browser()?;
    shell.answer(
        &mut browser,
        BrowserOutput::Callback(format!(
            "{SERVER}/app/callback?code=c1&state=forged&iss=https%3A%2F%2Fji.example"
        )),
    )?;
    assert_eq!(shell.http_count(), 0);
    let view = shell.view();
    assert!(!view.sign_in.busy);
    assert_eq!(
        view.sign_in.message.as_deref(),
        Some("La connexion n’a pas abouti. Réessayez.")
    );
    Ok(())
}

#[test]
fn a_code_traded_without_network_says_so() -> TestResult {
    let mut shell = Shell::launched(None, Cached::default())?;
    shell.send(Event::SignIn);
    let mut random = shell.take_random()?;
    shell.answer(&mut random, vec![4; 48])?;
    let mut browser = shell.take_browser()?;
    let url = crux_http::Url::parse(&browser.operation.url)?;
    let state = url
        .query_pairs()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.into_owned())
        .ok_or("no state")?;
    shell.answer(
        &mut browser,
        BrowserOutput::Callback(format!(
            "{SERVER}/app/callback?code=c1&state={state}&iss=https%3A%2F%2Fji.example"
        )),
    )?;
    let mut token = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    shell.answer(&mut token, offline())?;
    let view = shell.view();
    assert_eq!(view.screen, Screen::SignIn);
    assert!(!view.sign_in.busy);
    assert_eq!(
        view.sign_in.message.as_deref(),
        Some("Pas de réseau. Réessayez une fois connecté.")
    );
    Ok(())
}

#[test]
fn closing_the_browser_just_stops_waiting() -> TestResult {
    let mut shell = Shell::launched(None, Cached::default())?;
    shell.send(Event::SignIn);
    let mut random = shell.take_random()?;
    shell.answer(&mut random, vec![3; 48])?;
    let mut browser = shell.take_browser()?;
    shell.answer(&mut browser, BrowserOutput::Cancelled)?;
    let view = shell.view();
    assert!(!view.sign_in.busy);
    assert_eq!(view.sign_in.message, None);
    Ok(())
}

/// A 401 renews the token once; the refused request goes again with the new token.
#[test]
fn a_refused_token_is_renewed_and_the_request_sent_again() -> TestResult {
    let mut shell = Shell::launched(Some(session("a1", "r1")), Cached::default())?;
    let mut me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut me, status(401, ""))?;
    shell.answer(&mut page, status(401, ""))?;

    // One renewal for both
    let mut renew = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    assert_eq!(shell.http_count(), 0);
    let form = String::from_utf8(renew.operation.body.clone())?;
    assert!(form.contains("grant_type=refresh_token") && form.contains("refresh_token=r1"));
    shell.answer(&mut renew, ok_json(TOKENS))?;

    shell.take_secure(|operation| *operation == SecureStoreOperation::Save(session("a2", "r2")))?;
    let mut me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    assert_eq!(header(&me, "authorization"), Some("Bearer a2"));
    shell.answer(&mut me, ok_json(r#"{"lang":"en","unit_view":"us"}"#))?;
    shell.answer(&mut page, ok_json(r#"{"recipes":[{"id":1,"name":"Pie","updated_at":"2026-12-17T08:00:00Z"}],"next_cursor":null}"#))?;
    let view = shell.view();
    assert_eq!(view.screen, Screen::Recipes);
    assert_eq!(view.list.items.len(), 1);
    assert_eq!(view.settings.lang, app::Lang::En);
    assert_eq!(view.settings.units, app::Units::Us);
    Ok(())
}

#[test]
fn a_refused_renewal_ends_the_session_and_forgets_the_tokens() -> TestResult {
    let mut shell = Shell::launched(Some(session("a1", "r1")), Cached::default())?;
    let mut me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
    shell.answer(&mut me, status(401, ""))?;
    let mut renew = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    shell.answer(&mut renew, status(400, r#"{"error":"invalid_grant"}"#))?;

    let view = shell.view();
    assert_eq!(view.screen, Screen::SignIn);
    assert_eq!(
        view.sign_in.message.as_deref(),
        Some("Votre connexion a expiré : reconnectez-vous.")
    );
    shell.take_secure(|operation| *operation == SecureStoreOperation::Delete)?;
    // The cache stays until the next sign-in
    assert!(!shell.has_cache(|operation| *operation == CacheOperation::Clear));
    Ok(())
}

#[test]
fn a_second_401_after_a_renewal_ends_the_session() -> TestResult {
    let mut shell = Shell::launched(Some(session("a1", "r1")), Cached::default())?;
    let mut me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
    shell.answer(&mut me, status(401, ""))?;
    let mut renew = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    shell.answer(&mut renew, ok_json(TOKENS))?;
    let mut me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
    shell.answer(&mut me, status(401, ""))?;
    assert_eq!(shell.view().screen, Screen::SignIn);
    Ok(())
}

#[test]
fn a_renewal_without_network_keeps_the_session_offline() -> TestResult {
    let cached = Cached {
        recipes: vec![common::entry(1, "Tarte")],
        ..Cached::default()
    };
    let mut shell = Shell::launched(Some(session("a1", "r1")), cached)?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.answer(&mut page, status(401, ""))?;
    let mut renew = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    shell.answer(&mut renew, offline())?;
    let view = shell.view();
    assert_eq!(view.screen, Screen::Recipes);
    assert_eq!(
        view.list.banner.as_deref(),
        Some("Hors ligne : recettes enregistrées sur le téléphone.")
    );
    assert_eq!(view.list.items.len(), 1);
    Ok(())
}

#[test]
fn signing_out_leaves_nothing_on_the_phone() -> TestResult {
    let mut shell = Shell::signed_in(Cached::default())?;
    shell.send(Event::SignOut);
    assert_eq!(shell.view().screen, Screen::SignIn);
    shell.take_secure(|operation| *operation == SecureStoreOperation::Delete)?;
    shell.take_cache(&CacheOperation::Clear)?;
    Ok(())
}

#[test]
fn deleting_the_account_asks_first_then_signs_out() -> TestResult {
    let mut shell = Shell::signed_in(Cached::default())?;
    // Not without the confirmation
    shell.send(Event::ConfirmDeleteAccount);
    assert!(
        shell
            .take_http("DELETE", &format!("{SERVER}/v1/me"))
            .is_err()
    );

    shell.send(Event::AskDeleteAccount);
    assert!(shell.view().settings.confirming_delete);
    shell.send(Event::ConfirmDeleteAccount);
    assert!(shell.view().settings.deleting);
    let mut delete = shell.take_http("DELETE", &format!("{SERVER}/v1/me"))?;
    shell.answer(&mut delete, status(204, ""))?;

    let view = shell.view();
    assert_eq!(view.screen, Screen::SignIn);
    assert_eq!(
        view.sign_in.message.as_deref(),
        Some("Votre compte et vos recettes sont supprimés.")
    );
    shell.take_secure(|operation| *operation == SecureStoreOperation::Delete)?;
    shell.take_cache(&CacheOperation::Clear)?;
    Ok(())
}

#[test]
fn a_deletion_without_network_says_so_and_keeps_the_account() -> TestResult {
    let mut shell = Shell::signed_in(Cached::default())?;
    shell.send(Event::AskDeleteAccount);
    shell.send(Event::ConfirmDeleteAccount);
    let mut delete = shell.take_http("DELETE", &format!("{SERVER}/v1/me"))?;
    shell.answer(&mut delete, offline())?;
    let view = shell.view();
    assert_eq!(view.screen, Screen::Recipes);
    assert!(!view.settings.deleting);
    assert_eq!(
        view.settings.message.as_deref(),
        Some("Pas de réseau. Réessayez une fois connecté.")
    );
    Ok(())
}

/// The cache read at launch may hold an earlier account's recipes: once someone signs in, it
/// is dropped if it comes late.
#[test]
fn a_late_launch_cache_does_not_show_an_earlier_account() -> TestResult {
    let mut shell = Shell::new();
    shell.send(Event::Start(StartConfig {
        server: SERVER.into(),
        platform: Platform::Ios,
        locale: "fr-FR".into(),
    }));
    let mut cache = shell.take_cache(&CacheOperation::Load)?;
    let mut secure = shell.take_secure(|operation| *operation == SecureStoreOperation::Load)?;
    shell.answer(&mut secure, app::SecureStoreOutput::Loaded(None))?;

    shell.send(Event::SignIn);
    let mut random = shell.take_random()?;
    shell.answer(&mut random, vec![4; 48])?;
    let mut browser = shell.take_browser()?;
    let url = crux_http::Url::parse(&browser.operation.url)?;
    let state = url
        .query_pairs()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.into_owned())
        .ok_or("no state")?;
    shell.answer(
        &mut browser,
        BrowserOutput::Callback(format!(
            "{SERVER}/app/callback?code=c1&state={state}&iss=https%3A%2F%2Fji.example"
        )),
    )?;
    let mut token = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    shell.answer(&mut token, ok_json(TOKENS))?;

    shell.answer(
        &mut cache,
        app::CacheOutput::Loaded(Cached {
            recipes: vec![common::entry(9, "Recette d’un autre")],
            ..Cached::default()
        }),
    )?;
    assert_eq!(shell.view().list.items, []);
    Ok(())
}

/// Signs in from the sign-in screen, the code traded for `tokens`.
fn sign_in_with(shell: &mut Shell, tokens: &str) -> TestResult {
    shell.send(Event::SignIn);
    let mut random = shell.take_random()?;
    shell.answer(&mut random, vec![2; 48])?;
    let mut browser = shell.take_browser()?;
    let url = crux_http::Url::parse(&browser.operation.url)?;
    let state = url
        .query_pairs()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.into_owned())
        .ok_or("no state")?;
    shell.answer(
        &mut browser,
        BrowserOutput::Callback(format!(
            "{SERVER}/app/callback?code=c2&state={state}&iss=https%3A%2F%2Fji.example"
        )),
    )?;
    let mut token = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    shell.answer(&mut token, ok_json(tokens))?;
    Ok(())
}

const OTHER_TOKENS: &str =
    r#"{"access_token":"b1","refresh_token":"rb1","token_type":"Bearer","expires_in":3600}"#;

/// A renewal of the previous account that answers after someone else signed in neither
/// replaces the new tokens nor ends the new session.
#[test]
fn a_late_renewal_of_an_earlier_account_is_dropped() -> TestResult {
    for late in [ok_json(TOKENS), status(400, r#"{"error":"invalid_grant"}"#)] {
        let mut shell = Shell::launched(Some(session("a1", "r1")), Cached::default())?;
        let mut me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
        shell.answer(&mut me, status(401, ""))?;
        let mut renew = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
        shell.send(Event::SignOut);
        sign_in_with(&mut shell, OTHER_TOKENS)?;
        shell.pending.clear();

        shell.answer(&mut renew, late)?;
        assert_eq!(shell.view().screen, Screen::Recipes);
        assert!(shell.pending.is_empty(), "{:?}", shell.pending);
        shell.send(Event::Refresh);
        let page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
        assert_eq!(header(&page, "authorization"), Some("Bearer b1"));
    }
    Ok(())
}

/// Answers to the previous account's requests do not reach the next account's screens or
/// cache.
#[test]
fn late_answers_of_an_earlier_account_are_dropped() -> TestResult {
    let mut shell = Shell::launched(Some(session("a1", "r1")), Cached::default())?;
    let mut me = shell.take_http("GET", &format!("{SERVER}/v1/me"))?;
    let mut page = shell.take_http("GET", &format!("{SERVER}/v1/recipes"))?;
    shell.send(Event::SignOut);
    sign_in_with(&mut shell, OTHER_TOKENS)?;
    shell.pending.clear();

    shell.answer(&mut me, ok_json(r#"{"lang":"en","unit_view":"us"}"#))?;
    shell.answer(&mut page, ok_json(r#"{"recipes":[{"id":1,"name":"Pie","updated_at":"2026-12-17T08:00:00Z"}],"next_cursor":null}"#))?;
    let view = shell.view();
    assert_eq!(view.list.items.len(), 0);
    assert_ne!(view.settings.units, app::Units::Us);
    assert!(shell.pending.is_empty(), "{:?}", shell.pending);
    Ok(())
}

/// A busy token endpoint answers the requests that waited: the deletion stops waiting.
#[test]
fn a_busy_renewal_stops_a_waiting_deletion() -> TestResult {
    let mut shell = Shell::signed_in(Cached::default())?;
    shell.send(Event::AskDeleteAccount);
    shell.send(Event::ConfirmDeleteAccount);
    let mut delete = shell.take_http("DELETE", &format!("{SERVER}/v1/me"))?;
    shell.answer(&mut delete, status(401, ""))?;
    let mut renew = shell.take_http("POST", &format!("{SERVER}/oauth/token"))?;
    shell.answer(&mut renew, status(503, ""))?;
    let view = shell.view();
    assert_eq!(view.screen, Screen::Recipes);
    assert!(!view.settings.deleting);
    Ok(())
}
