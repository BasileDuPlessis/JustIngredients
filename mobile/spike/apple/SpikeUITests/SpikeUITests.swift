import XCTest

/// Drives the M0 scenarios (no CLI can tap the iOS simulator). Results are printed for MEASURES.md.
final class SpikeUITests: XCTestCase {
    private let app = XCUIApplication()

    private func footer() -> String {
        let pred = NSPredicate(format: "label BEGINSWITH 'Source'")
        let el = app.staticTexts.matching(pred).firstMatch
        _ = el.waitForExistence(timeout: 5)
        return el.label
    }

    private func trial(_ name: String) {
        app.buttons["Essais"].tap()
        let item = app.buttons[name]
        XCTAssertTrue(item.waitForExistence(timeout: 3), "menu item \(name)")
        item.tap()
    }

    func test1LateResponse() {
        app.launch()
        _ = app.staticTexts["Tarte aux pommes"].waitForExistence(timeout: 5)
        trial("Ouvrir lent (8 s)")
        let start = Date()
        trial("Quitter l'écran")
        let elapsed = Date().timeIntervalSince(start)
        sleep(9)
        let left = app.staticTexts["Écran quitté"].exists
        XCTAssertTrue(footer().hasSuffix("1"), "M0 late: leave after \(elapsed) s, left=\(left), footer=\(footer())")
    }

    func test2GuardedPanic() {
        app.launch()
        _ = app.staticTexts["Tarte aux pommes"].waitForExistence(timeout: 5)
        let before = footer()
        trial("Panique gardée")
        sleep(1)
        XCTAssertEqual(app.state, .runningForeground, "guarded panic must not crash the app")
        trial("Ouvrir")
        sleep(2)
        // The Crux Core is poisoned: the app lives but the screen no longer changes.
        XCTAssertEqual(app.state, .runningForeground, "app alive after open on a poisoned Core")
        XCTAssertEqual(footer(), before, "poisoned Core: view frozen")
    }

    func test3UnguardedPanic() {
        app.launch()
        trial("Panique non gardée")
        sleep(2)
        print("M0 unguarded: state=\(app.state.rawValue) (4 = foreground, 1 = not running)")
    }
}
