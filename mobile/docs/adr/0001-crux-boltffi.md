# ADR 1 — Cœur Rust avec Crux + BoltFFI (et non UniFFI seul)

- Statut : accepté (2026-12-15)
- Date : 2026-12-15
- Concerne : `mobile/` en entier ; plan `specs/tasks/mobile-app.md` §2, §4, §7, §11
- Source : essai M0 (tag git `spike-m0`, dossier `mobile/spike/` ; mesures dans `mobile/docs/m0-mesures.md`)

## Contexte

Le propriétaire a choisi le 2026-12-15 un cœur Rust avec Crux et BoltFFI, et des interfaces
natives SwiftUI et Compose. UniFFI seul était le repli si l'essai M0 échouait (plan, annexe).
M0 devait montrer, sur un écran « liste de recettes » : effets `Http` et `Cache` exécutés en
Rust par le routeur, `Render` au natif, comportement sur panique et réponse tardive, tailles,
code natif écrit à la main, confort de débogage.

## Ce que M0 a montré

| Critère | Résultat |
|---|---|
| Builds | Les deux apps en release du premier coup ; signatures de `Core.swift` et `Core.kt` justes, rien à corriger |
| Routeur d'effets en Rust | `Http` (reqwest, tokio sur son thread) et `Cache` (rusqlite sur son thread) marchent ; `Render` revient au natif depuis n'importe quel thread |
| Réponse tardive | ignorée par le cœur (id de génération), mesurée sur les deux plateformes |
| Hors ligne à froid | liste lue dans SQLite, bandeau affiché, sur les deux plateformes |
| Code natif à la main | 124 lignes Kotlin, 120 lignes Swift (dont la boucle shell écrite à la main, voir plus bas) |
| Tailles | APK 12,6 Mo pour 2 ABI, `libshared.so` arm64 5,3 Mo ; iOS `.app` 7,9 Mo, `.ipa` non signé zippé 2,9 Mo |
| Débogage | `tracing` vers Logcat et os_log lisible, paniques avec fichier et ligne Rust ; lldb pas essayé |
| Tests du cœur | 5 tests `cargo test`, sans réseau ni simulateur |

Défauts trouvés, et leur sort :
- **Pages de 16 Ko perdues** avec boltffi 0.29.3 (`boltffi pack android` relie le `.so` sans
  l'option ; Google Play le refuserait). **Corrigé** en passant à boltffi 0.32.1 :
  `[targets.android.link] extra_args` (boltffi#873). Vérifié : alignement `0x4000` dans l'APK.
- **`deployment_target` non transmis à cargo** (0.29.3 et 0.32.1) : contourné par `[env]` dans
  `.cargo/config.toml`. Candidat pour l'ADR 3, aucune issue trouvée.
- **`crux_http::Http::get` panique sur une URL invalide** (documenté, encore sur master) :
  le cœur valide l'URL avant. Premier cas de l'ADR 3.
- **Panique non gardée** : BoltFFI ne pose pas de `catch_unwind` ; l'app plante (SIGABRT).
- **Panique gardée** : interceptée, mais le `Core` Crux est **empoisonné** (le `RwLock` du
  modèle reste en erreur, comportement documenté, inchangé sur master).
- **Le HTTP fait en Rust échappe à ATS (iOS) et au cleartext d'Android** : `http://` passe
  sans exception sur les deux plateformes.

## Décision

**On garde Crux + BoltFFI.** Aucun critère de M0 n'a échoué ; le seul bloquant (pages de
16 Ko) est réglé par une version publiée. UniFFI seul n'apporterait pas l'état des écrans
écrit une fois ni les tests du cœur sans réseau, qui sont la raison du choix.

Versions fixées (`=x.y.z`) : crux_core et crux_http **0.20.0**, boltffi et boltffi_cli
**0.32.1**, facet **0.46.5**. boltffi ne dépend pas de facet : la paire 0.29.3 des exemples de
Crux 0.20 n'était pas une contrainte. crux_core 0.21 n'est pas sortie : la montée se fera
volontairement, avec son guide de migration. En 0.20, le « Core généré » (`EffectHandler`,
`CoreBridge`) n'existe pas : la boucle shell est écrite à la main (environ 50 lignes par
plateforme), à remplacer à la montée en 0.21.

Règles qui en découlent :
1. **Paniques.** `panic = "unwind"` en release ; chaque fonction exportée passe par
   `catch_unwind` (`guarded` dans le pont). Après une panique interceptée, le pont **jette et
   recrée le Core**, puis relit le cache, et le `ViewModel` affiche une erreur générique au lieu
   d'un écran figé. Un test par plateforme provoque une panique et vérifie ce retour.
2. **Dépendances qui paniquent.** À chaque montée de Crux, BoltFFI ou Facet, relire les sections
   `# Panics` des fonctions appelées ; chaque cas est contourné côté Rust et suivi par l'ADR 3.
3. **HTTPS seulement.** Le cœur refuse toute URL qui n'est pas `https://`, sauf sous une option
   de compilation réservée aux builds de développement (faux serveur local). ATS et la
   politique cleartext d'Android ne nous protègent pas.
4. **Android** : `[targets.android.link] extra_args = ["-Wl,-z,max-page-size=16384"]` dans
   `boltffi.toml`, `ndkVersion` dans `build.gradle.kts` (sans lui, AGP ne strippe pas : APK de
   29,8 Mo), et la CI vérifie l'alignement avec `llvm-readelf -l`.
5. **iOS** : `IPHONEOS_DEPLOYMENT_TARGET` dans `[env]` de `.cargo/config.toml`, aligné sur
   `deployment_target` (iOS 17), jusqu'à correction chez BoltFFI.

Changements d'API vus en passant de boltffi 0.29.3 à 0.32.1 : `boltffi::scaffolding!()` à la
racine de la crate, `#[boltffi::export]` sur la struct exportée en plus de son `impl`.

## Ce que M0 n'a pas montré

Vrai téléphone, rotation, arrière-plan et mort du processus ; débogueur natif (lldb) ;
taille livrée mesurée par bundletool et `.ipa` signée amincie par l'App Store ; temps de
démarrage hors émulateur. Ces points passent à M7, M8 et M10.

## Conséquences

- Deux outils 0.x empilés, à versions fixées ; chaque montée est une tâche, avec builds réels.
- Les effets exécutés en Rust restent le chemin le moins rodé de Crux (#623) : les types
  générés listent des effets `http` et `cache` que le natif ne reçoit jamais (cas « ne doit
  pas arriver » dans les deux shells).
- Le repli UniFFI reste possible à moindre coût tant que `domain` (règles métier, partagé
  avec le serveur) ne dépend ni de Crux ni de BoltFFI.
