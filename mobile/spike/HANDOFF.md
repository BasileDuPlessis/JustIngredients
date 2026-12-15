# M0 — note de reprise (2026-12-15)

Essai jetable. Plan : `specs/tasks/mobile-app.md` §2, §4, §7, §11, §13 (M0), §14.
Plan détaillé de l'essai, validé : `~/.claude/plans/swirling-snuggling-reef.md`.

## État
- **Marche** : cœur Rust (`shared/`), `cargo test -p shared` = 5 tests verts (ouverture,
  hors ligne + cache, réponse serveur mise en cache, réponse tardive après `Leave` ignorée,
  URL invalide sans panique). Génération des types Swift/Kotlin (`codegen`) OK.
- **Jamais compilé** : `boltffi pack android|apple`, projet Gradle, projet Xcode, code Swift
  et Kotlin (les signatures de `CoreFfi` côté natif sont supposées : `CoreFfi(shell, dbPath)`,
  `update(data) -> Bool`, `view() -> bytes`, `panicUnguarded()` ; à ajuster aux bindings).
- `boltffi.toml` limite déjà Android à `arm64` + `x86_64`, iOS et simulateur à `arm64`
  (noms des valeurs pas encore vérifiés par un build).

## Constats déjà faits (ne pas relire la doc Crux)
- crux_core **0.21 non sortie** ; on est sur `=0.20.0` + crux_http `=0.20.0` + boltffi
  `=0.29.3` + facet `=0.46.5` (paire des exemples au tag `crux_core-v0.20.0`).
  boltffi 0.32.1 = master (0.21-dev).
- Le « Core généré » (EffectHandler, CoreBridge) n'existe que sur master : en 0.20 la boucle
  shell est écrite à la main (`Core.swift`, `Core.kt`).
- Routeur : `EffectRouter` + `Routes` ; Http → `http_handler.rs` (reqwest, tokio
  current-thread sur son thread), Cache → `cache_handler.rs` (rusqlite sur son thread ; le
  chemin arrive en premier job car `Routes::new` ne prend pas d'argument), Render →
  `Serialized` → callback `CruxShell::process_effects` (peut venir de n'importe quel thread,
  y compris pendant `update` : iOS AsyncStream → MainActor, Android `Handler.post`).
- `ffi::Effect` ne contient que `Render`, en **index 0** comme dans `app::Effect` (bincode).
  Les types générés listent quand même `http`/`cache` → cas « ne doit pas arriver » (#623).
- `crux_http::Http::get` fait `parse().unwrap()` sur l'URL → le cœur valide l'URL avant.
  Premier cas de l'ADR 3 (contribution au projet d'origine, non publiée).
- Le HTTP fait en Rust échappe à ATS (iOS) et au cleartext (Android) → à noter dans l'ADR 1.
- Paniques : `catch_unwind` dans `ffi.rs` (`guarded`) ; `panic_unguarded()` sert à mesurer
  ce que fait BoltFFI sans garde. Après une panique gardée, vérifier si le Core est empoisonné.

## Environnement (installé)
Xcode 27.3 (licence acceptée ; runtime iOS en téléchargement le 2026-12-15), JDK 17
(brew openjdk@17), SDK Android 36, build-tools 36.1, NDK 27.3.13750724, émulateur + image
`system-images;android-36;google_apis;arm64-v8a` (AVD pas encore créé), cargo-ndk 4.1.2,
boltffi_cli 0.29.3, xcodegen, just, gradle 9.9 (wrapper du projet : 8.13, AGP 8.13 refuse
Gradle ≥ 9.6), kotlin-lsp. Variables dans `~/.zshrc` : `JAVA_HOME`, `ANDROID_HOME`,
`ANDROID_NDK_HOME`. Ne jamais lancer `sudo` (BeyondTrust demande une confirmation).

## Commandes
```bash
cd mobile/spike
cargo test -p shared
cargo run -p fake-server                       # http://127.0.0.1:8787/v1/recipes?delay_ms=3000
cd shared
cargo run --bin codegen --features codegen,facet_typegen -- -l kotlin -o ../Android/generated
cargo run --bin codegen --features codegen,facet_typegen -- -l swift  -o ../apple/generated
boltffi pack android --release                 # .so + bindings Kotlin
boltffi pack apple --release                   # XCFramework + package Swift
cd ../Android && ./gradlew -q :app:assembleRelease
cd ../apple && xcodegen && xcodebuild -quiet -scheme SpikeApp \
  -destination 'platform=iOS Simulator,name=iPhone 17' build
```
URL du faux serveur : `http://localhost:8787` (simulateur), `http://10.0.2.2:8787` (émulateur).

## Étapes suivantes
1. `boltffi pack android` → Gradle → AVD + émulateur → écran affiché.
2. Runtime iOS installé → `boltffi pack apple` → xcodegen → simulateur.
3. Mesures dans `MEASURES.md` : panique gardée et non gardée, réponse tardive
   (« Ouvrir lent » puis « Quitter l'écran »), hors ligne (serveur arrêté), tailles APK
   et .app release, `wc -l` Swift/Kotlin écrits à la main, confort de débogage.
4. ADR 1 (Crux + BoltFFI ou UniFFI) et ADR 2 (DTO écrits à la main) dans
   `mobile/docs/adr/` ; §4 du plan avec les versions confirmées.
