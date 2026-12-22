import XCTest

/// The whole read-only path, against scripts/fake-server.py (its recipes are fixed): the
/// screens draw the core's view and send its events. Run by scripts/test-ios-ui.sh.
final class SignedInFlowTests: XCTestCase {
    private let app = XCUIApplication()

    override func setUp() {
        continueAfterFailure = false
        app.launchArguments += ["-AppleLanguages", "(en)", "-AppleLocale", "en_US"]
        app.launch()
    }

    func testSignInReadARecipeAndSignOut() {
        signInIfNeeded()

        // The list, then a recipe.
        let tarte = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Tarte aux pommes'")).firstMatch
        XCTAssertTrue(tarte.waitForExistence(timeout: 10), "the list shows the fake recipes")
        keepScreenshot("list")
        tarte.tap()
        XCTAssertTrue(app.navigationBars["Tarte aux pommes"].waitForExistence(timeout: 5))
        XCTAssertTrue(ingredient(containing: "250 g").waitForExistence(timeout: 5), "farine, 250 g")

        // Pull to refresh: the fake server answers 304 (same ETag), which is no error.
        let list = app.collectionViews.firstMatch
        list.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.15))
            .press(forDuration: 0.1, thenDragTo: list.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.9)))
        XCTAssertFalse(app.staticTexts["banner"].waitForExistence(timeout: 3), "a 304 shows no banner")
        XCTAssertTrue(ingredient(containing: "250 g").exists, "the recipe is still shown")

        // Scaling, computed in the core on the phone.
        let scale = app.textFields["Scale"]
        scale.tap()
        scale.typeText("x2\n")
        XCTAssertTrue(ingredient(containing: "500 g").waitForExistence(timeout: 5), "x2 doubles the flour")
        keepScreenshot("recipe x2")

        // Another unit view: the flour is no longer in grams.
        app.buttons["US"].tap()
        XCTAssertFalse(ingredient(containing: "500 g").waitForExistence(timeout: 2), "US units convert")
        keepScreenshot("recipe US")

        // A linked recipe opens above; back twice reaches the list.
        app.swipeUp()
        app.buttons["Pâte brisée"].tap()
        XCTAssertTrue(app.navigationBars["Pâte brisée"].waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Tarte aux pommes"].waitForExistence(timeout: 5))
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(app.navigationBars["Recipes"].waitForExistence(timeout: 5))

        // Settings, then sign out: back to the sign-in screen.
        app.buttons["Settings"].tap()
        let signOut = app.buttons["Sign out"]
        XCTAssertTrue(signOut.waitForExistence(timeout: 5))
        keepScreenshot("settings")
        signOut.tap()
        XCTAssertTrue(app.buttons["Sign in with Telegram"].waitForExistence(timeout: 5))
    }

    /// Signs in through the sheet, unless a session was left by an earlier run.
    private func signInIfNeeded() {
        let signIn = app.buttons["Sign in with Telegram"]
        let recipes = app.navigationBars["Recipes"]
        guard signIn.waitForExistence(timeout: 5) else {
            XCTAssertTrue(recipes.exists, "neither signed in nor signed out")
            return
        }
        // Against the fake server the sheet is ephemeral: no system question to answer.
        signIn.tap()
        XCTAssertTrue(recipes.waitForExistence(timeout: 15), "the fake sign-in came back")
    }

    /// Kept in the result bundle (build/Logs/Test), to look at the screens.
    private func keepScreenshot(_ name: String) {
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func ingredient(containing text: String) -> XCUIElement {
        app.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
    }
}
