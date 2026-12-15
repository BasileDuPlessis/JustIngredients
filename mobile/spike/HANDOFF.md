# M0 — note de reprise (2026-12-15)

Essai jetable. Plan : `specs/tasks/mobile-app.md` §2, §4, §7, §11, §13 (M0), §14.
Plan détaillé de l'essai, validé : `~/.claude/plans/swirling-snuggling-reef.md`.

## État
- **Marche** : cœur Rust (`shared/`), `cargo test -p shared` = 5 tests verts (ouverture,
  hors ligne + cache, réponse serveur mise en cache, réponse tardive après `Leave` ignorée,
  URL invalide sans panique). Génération des types Swift/Kotlin (`codegen`) OK.
- **Marche aussi (2026-12-15, après-midi)** : les deux apps compilent en release et tournent
  (émulateur API 36, simulateur iPhone 17) ; signatures de `CoreFfi` justes, rien à corriger.
  Toutes les mesures sont faites : voir `MEASURES.md`. Il ne reste que l'étape 4 (ADR).
- Constats clés pour les ADR : panique gardée = Core Crux empoisonné (à recréer) ; panique
  non gardée = plantage ; `ndkVersion` obligatoire pour stripper le `.so` ; BoltFFI ignore
  `deployment_target` pour cargo (`IPHONEOS_DEPLOYMENT_TARGET=17.0` à exporter) ; `Open` ne
  remet pas `source` à zéro (défaut du cœur du spike).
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
source env.sh                                   # JAVA_HOME, ANDROID_HOME, ANDROID_NDK_HOME
# IPHONEOS_DEPLOYMENT_TARGET=17.0 vient de `[env]` dans .cargo/config.toml (vérifié)
cd shared
cargo run --bin codegen --features codegen,facet_typegen -- -l kotlin -o ../Android/generated
cargo run --bin codegen --features codegen,facet_typegen -- -l swift  -o ../apple/generated
boltffi pack android --release                 # .so + bindings Kotlin
boltffi pack apple --release                   # XCFramework + package Swift
cd ../Android && ./gradlew -q :app:assembleRelease
cd ../apple && xcodegen && xcodebuild -quiet -scheme SpikeApp \
  -destination 'platform=iOS Simulator,name=iPhone 17' build   # `test` : SpikeUITests, vert
# schéma SpikeCrash : test3UnguardedPanic seul, plante par conception (rouge attendu)
```
AVD `spike36` écrit à la main dans `~/.android/avd/` (avdmanager de brew ne voit pas le SDK).
Pas d'app Simulator avec Xcode 27.3 : `simctl` + XCUITest seulement.
URL du faux serveur : `http://localhost:8787` (simulateur), `http://10.0.2.2:8787` (émulateur).

## Revue de fin de session (2026-12-15)

**Bloquant trouvé à la revue** : `boltffi pack android` relie à nouveau `libshared.a` + `jni_glue.c`
sans `-z max-page-size=16384` → `.so` de l'APK aligné sur 4 Ko (celui de cargo est à 16 Ko).
Google Play le refuserait ; boltffi_cli 0.29.3 n'a pas d'option. Argument pour l'ADR 1, cas ADR 3.

Contournements rendus durables le 2026-12-15 (étape 0 faite, vérifiée : pack iOS sans
variable exportée, `xcodebuild test -scheme SpikeApp` vert avec test1 et test2, APK release,
`cargo test`). Pour mémoire :
1. Variables d'environnement copiées dans `/tmp/spike-env.sh` (le shell ne charge pas
   `~/.zshrc`) : fichier hors dépôt, perdu. À remplacer par un `mobile/spike/env.sh` versionné
   (copier les lignes 16-19 de `~/.zshrc`, `IPHONEOS_DEPLOYMENT_TARGET=17.0`) ou des recettes `just`.
2. `IPHONEOS_DEPLOYMENT_TARGET` : écrit seulement dans un commentaire de `boltffi.toml`. Essayer
   `[env]` dans `.cargo/config.toml` (non testé). Les issues BoltFFI n'ont pas été cherchées
   avant la lecture du code (écart à l'ADR 3) : peut-être déjà corrigé en 0.32.
3. « Ouvrir lent » : 3 s sur Android, 8 s sur iOS → remettre les deux apps à 8 s.
4. `test3UnguardedPanic` plante par conception → `xcodebuild test` toujours rouge : le passer
   dans un schéma à part. `test2GuardedPanic` n'affirme rien (conclusion tirée des logs).
5. Ne pas commiter `shared/target/` (créé par boltffi) ; `apple/SpikeApp/Info.plist` est généré
   par xcodegen.

Fragile mais acceptable pour un essai : AVD écrit à la main (cause côté avdmanager de brew non
cherchée) ; essais Android par coordonnées codées en dur via `adb shell input tap` (pas
rejouables) ; commentaire `ndkVersion` (« AGP ne trouve pas llvm-strip ») déduit, seul l'effet
est prouvé.

Mesures moins solides qu'écrit dans `MEASURES.md` : « 6,7 Mo livrés » est un calcul, pas
bundletool ; `.ipa` non signé, sans amincissement App Store, strip du binaire non vérifié ;
débogueur natif (lldb) jamais essayé, seuls les logs ont été jugés ; temps de démarrage sur
émulateur sans valeur ; ~50 lignes de XCUITest hors du compte Swift.

À reprendre dans les ADR : Core mort après une panique gardée (l'écran se fige sans message :
recréer le Core et recharger le cache) ; panique non gardée = comportement normal de Rust à la
frontière FFI, BoltFFI ne pose pas de `catch_unwind` ; HTTP en clair accepté sur les deux
plateformes (Rust échappe à ATS et au cleartext Android) : imposer HTTPS dans le cœur ;
`Open` ne remet pas `source` à zéro (non corrigé). Non testé (hors M0) : vrai téléphone,
rotation, arrière-plan, mort du processus.

Commité le 2026-12-15 (étape 0). Règles respectées : aucun `unwrap`, `src/` intact, code généré non modifié.

## Fait le 2026-12-15 (soir)
- boltffi passé à **0.32.1** (avec crux 0.20) : pages de 16 Ko corrigées par
  `[targets.android.link] extra_args` (boltffi#873), vérifié dans l'APK ; `deployment_target`
  toujours ignoré pour cargo (`[env]` gardé). Changements : `boltffi::scaffolding!()` dans
  `lib.rs`, `#[boltffi::export]` sur `struct CoreFfi`. CLI 0.32.1 installé dans `~/.cargo/bin`
  (remplace 0.29.3).
  Tests verts : `cargo test`, `xcodebuild test -scheme SpikeApp`, essai Android à l'émulateur.
- ADR 1 et ADR 2 écrits (`mobile/docs/adr/`, acceptés le 2026-12-15), §4 et §6 du plan à jour.
- Recherche amont (ADR 3) : 16 Ko → déjà corrigé (#873) ; `deployment_target` → aucune issue
  (#192 parle de macOS) ; `Http::get` `unwrap` → encore sur master, aucune issue, et
  `HttpError::Url` existe déjà ; Core empoisonné → documenté, pas de contribution.
  Crux demande une issue ou une discussion avant toute PR (`CONTRIBUTING.md`).

## Étapes suivantes
1. ADR 1 et 2 acceptés le 2026-12-15.
2. ADR 3, cas `crux_http` : **prêt en local** (2026-12-15), dans `~/Documents/upstream/` (hors
   dépôt, déplacé depuis `/tmp` le 2026-12-15) : branche `fix/http-no-panic-on-bad-url` du clone `crux` (3 fichiers, 4 tests,
   fmt + clippy CI + tests `crux_http` verts), portage 0.20 dans `crux-0.20` (le spike passe avec
   `[patch.crates-io]` sur `crux_core` **et** `crux_http`), brouillons `drafts/issue.md` et
   `drafts/pr.md`. Pas de CLA ni de DCO ; Crux veut une issue acceptée avant la PR ; pas d'entrée
   de changelog (faite à la release). Avant la PR : vérifier que les 9 tests typegen TS et 2
   doctests de `crux_core` échouent aussi sur master (environnement, `tsc` ?).
   Branches poussées sur le fork `BasileDuPlessis/crux` (2026-12-15).
   Issue publiée le 2026-12-15 : redbadger/crux#730 (compte `BasileDuPlessis`, auteur
   `basile.duplessis@gmail.com`, validés par le propriétaire). PR (texte `drafts/pr.md`, à
   faire valider à nouveau) quand les mainteneurs auront accepté l'issue. Cas BoltFFI
   `deployment_target` : brouillon `drafts/boltffi-deployment-target.md` (code relu : `main` ne
   transmet toujours pas la valeur à cargo, seule #192 en parle), à faire valider.
3. Clore M0 : jeter ou archiver `mobile/spike/`, puis M1 (décisions §12 à demander avant).
