# M0 — mesures

Versions : crux_core / crux_http `=0.20.0`, boltffi `=0.29.3`, facet `=0.46.5`.
Faux serveur local (`cargo run -p fake-server`), app en **release** (R8 + LTO, `opt-level = "z"`).

## Android (2026-12-15, émulateur API 36 arm64, AVD `spike36`)

| Mesure | Résultat |
|---|---|
| Build | `boltffi pack android --release` puis `./gradlew :app:assembleRelease` : vert du premier coup, aucune signature à corriger dans `Core.kt` |
| Écran | liste affichée depuis le serveur, démarrage à froid 300 à 700 ms (`am start -W`) |
| Réponse tardive | « Ouvrir lent » puis « Quitter l'écran » avant 3 s (mesuré avec 3 s ; délai porté à 8 s depuis, comme iOS) : écran quitté conservé, « périmées ignorées : 1 » |
| Hors ligne, à froid | serveur arrêté, app relancée : liste lue dans SQLite, bandeau « Hors ligne : recettes du cache », « Source : cache » |
| Panique gardée | interceptée par `catch_unwind` (`ffi.rs`), app vivante, log Logcat avec fichier et ligne. **Mais le Core est empoisonné** : le `RwLock` du modèle Crux reste en erreur et chaque `update` suivant panique (`crux_core-0.20.0/src/core/mod.rs:95`, comportement documenté). Seul remède : recréer le Core |
| Panique non gardée | BoltFFI n'intercepte rien : « panic in a function that cannot unwind », `SIGABRT`, l'app plante |
| Taille APK release | 12,6 Mo pour 2 ABI ; `libshared.so` 5,3 Mo (arm64) et 5,9 Mo (x86_64) ; environ 6,7 Mo livrés à un téléphone arm64 |
| Kotlin écrit à la main | 124 lignes (`Core.kt` 47, `MainActivity.kt` 77) ; Rust du spike : 785 lignes |
| Débogage | `tracing` vers Logcat (tag `JustIngredients`) lisible ; message de panique avec fichier et ligne Rust. Pas encore essayé : débogueur natif (lldb) dans Android Studio |

Pièges rencontrés :
- `boltffi pack android` relie `libshared.a` avec `jni_glue.c` en un nouveau `.so`, sans
  stripper : le `strip = "symbols"` du profil ne s'applique pas. Sans `ndkVersion` dans
  `app/build.gradle.kts`, AGP ne strippe pas non plus : APK de 29,8 Mo, `.so` de 14,8 Mo.
- **Pages de 16 Ko perdues** : le `.so` de cargo est aligné sur 16 Ko (`.cargo/config.toml`),
  mais celui que relie `boltffi pack android` est à 4 Ko (`llvm-readelf -l` : `0x1000`), et
  boltffi_cli 0.29.3 n'a aucune option pour ça. Google Play refuserait l'APK. Non corrigé.
- `avdmanager` installé par brew ne voit pas le SDK de `~/Library/Android/sdk` : AVD écrit à la
  main (`~/.android/avd/spike36.ini` et `spike36.avd/config.ini`).
- AGP 8.13 télécharge seul les build-tools 35 au premier build.
- Défaut du cœur (spike) : `Open` ne remet pas `source` à zéro, donc un `Open` hors ligne après
  un succès affiche encore « Source : serveur ».

## iOS (2026-12-15, simulateur iPhone 17, iOS 27.3)

| Mesure | Résultat |
|---|---|
| Build | `boltffi pack apple --release` (avec `IPHONEOS_DEPLOYMENT_TARGET=17.0`), `xcodegen`, `xcodebuild` Release : vert, aucune signature à corriger dans `Core.swift` |
| Écran | liste affichée depuis le faux serveur (`http://localhost:8787`, sans exception ATS : le HTTP passe par Rust) |
| Taille, Release arm64 pour iPhone | `.app` 7,9 Mo, binaire 8,1 Mo ; zippé en `.ipa` non signé 2,9 Mo |
| Swift écrit à la main | 120 lignes (`Core.swift` 62, `SpikeApp.swift` 58) |
| Réponse tardive | XCUITest (`SpikeUITests`) : « Ouvrir lent (8 s) » puis « Quitter l'écran », « périmées ignorées : 1 ». Le délai est passé de 3 à 8 s sur iOS parce que XCUITest met 3,7 s à toucher le second élément du menu |
| Hors ligne, à froid | serveur arrêté, app relancée : bandeau « Hors ligne : recettes du cache », « Source : cache » |
| Panique gardée | comme Android : interceptée, app vivante, puis Core empoisonné (`Model RwLock was poisoned`) au « Ouvrir » suivant |
| Panique non gardée | comme Android : « panic in a function that cannot unwind », l'app plante (XCTest le signale comme un crash) |
| Débogage | `tracing-oslog` vers `log stream` (subsystem `com.justingredients.spike`, catégories `core` et `shell`), lisible ; paniques avec fichier et ligne. Xcode 27.3 est installé sans l'app Simulator : aucune fenêtre, tout passe par `simctl` et XCUITest |

Piège : boltffi_cli 0.29.3 n'utilise `deployment_target` que pour `Package.swift` ; cargo lie
pour iOS 10 et aws-lc échoue sur `___chkstk_darwin`. Il faut
`IPHONEOS_DEPLOYMENT_TARGET=17.0`, mis dans `[env]` de `.cargo/config.toml` (cas pour l'ADR 3).
