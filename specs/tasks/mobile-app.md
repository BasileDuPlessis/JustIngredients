# Application mobile iOS et Android : Rust + Crux + BoltFFI + SwiftUI / Compose (plan)

Statut : M0 fait (ADR 1 à 3), M1 fait (squelette), M2 en production (2026-12-16), M3 et M4 en production (v48, 2026-12-17), M5, M6 et M7 faits dans le code (2026-12-17), M8 fait dans le code (2026-12-18), M9 fait dans le code (2026-12-19), M10 fait sur Android (2026-12-22 ; l'iPhone attend le compte Apple), M11 à faire.
- 2026-12-14 : plan rédigé à partir du code en v46 (schéma 17) et de l'architecture cible du
  propriétaire (moteur Rust partagé, deux interfaces natives, sans WebView).
- 2026-12-15 : le propriétaire choisit **Crux + BoltFFI** à la place d'UniFFI seul.
- 2026-12-15 : M0 clos. Le code de l'essai est retiré du dépôt et reste lisible au tag git
  `spike-m0` ; les mesures sont dans `mobile/docs/m0-mesures.md`. Décisions 1 et 2 du §12 prises.
- 2026-12-15 : M2, `domain` déménagé dans `domain/` à la racine, le serveur passe dans `server/` (détail
  sous le tableau du §13).

UniFFI seul reste la solution de repli si l'essai M0 échoue (annexe). Ce plan remplace l'étude
`android-app.md`.

## 1. Objectif de la v1

Lire ses recettes sur iPhone et sur Android, même hors ligne : liste, recherche, fiche (vue
d'unités, mise à l'échelle, mémo, recettes liées). Lecture seule : la création (photo, texte)
reste dans le bot et les assistants. Pas d'images : le serveur ne garde pas les photos.

## 2. Architecture retenue

Le code Rust est **dans l'app** : il est compilé en natif, dans un `.so` par processeur dans
l'APK, et dans un XCFramework lié au binaire iOS. Il tourne sur le téléphone. Le serveur Fly ne
sert qu'à `/v1`.

```text
   SwiftUI (iOS)                 Jetpack Compose (Android)
   dessine le ViewModel,         dessine le ViewModel,
   envoie des événements,        envoie des événements,
   exécute les effets système    exécute les effets système
        |                                  |
  types Swift générés  ← BoltFFI →  types Kotlin générés   (jamais modifiés à la main)
        +----------------+-----------------+
                         |
              shared : pont Crux + routeur d'effets
                 |                          |
        cœur Crux (app)            effets exécutés en Rust
   update(event, model) → Command      Http  → reqwest + tokio  → API REST /v1
   view(model) → ViewModel             Cache → rusqlite         → SQLite local
                 |
              domain  ←── aussi utilisé par le serveur (section 3.1)
```

**Les effets.** Le cœur ne fait aucune entrée-sortie : il **demande** des effets, et le
routeur d'effets envoie chacun à un exécutant :
- **en Rust**, écrit une fois : HTTP avec reqwest, cache avec rusqlite ;
- **au natif** : Keychain et Keystore, navigateur de connexion (`ASWebAuthenticationSession`,
  Custom Tabs), écran gardé allumé, et `Render` (« redessine »).

L'état des écrans (chargement, erreurs, hors ligne, échelle) est **dans le cœur Rust** et non
dans des ViewModels Swift et Kotlin. C'est un écart volontaire au document du propriétaire, qui
le plaçait côté natif, accepté avec le choix de Crux.

Règles non négociables, reprises du document du propriétaire :
- une seule implémentation des règles métier, en Rust ;
- deux interfaces réellement natives (ni WebView, ni Flutter, ni React Native, ni Tauri) ;
- aucun appel à l'API depuis Swift ou Kotlin ;
- aucune panique à travers la frontière FFI ;
- aucun secret serveur dans l'app ;
- les bindings et les bibliothèques sont générés depuis les mêmes sources.

Exemple de code du cœur, de son test et des écrans : section 14.

## 3. Ce que le document ne dit pas, ou ce qui ne colle pas encore au projet

1. **« Une seule implémentation des règles métier » vaut aussi pour le serveur.**
   - Les règles existent déjà dans le serveur : `src/units.rs`, `src/conversion.rs`,
     `src/unit_view.rs`, `src/engine/scaling.rs`, `src/recipe_parts.rs`. Ils n'utilisent ni la
     base ni tokio (vérifié le 2026-12-14). Restent à vérifier leurs appels à `search::fold`,
     `validation::parse_*` et `extraction::mapping::format_quantity`.
   - Ces fichiers **déménagent** dans `domain/` (à la racine, ni au serveur ni au mobile), et le
     serveur et le cœur mobile en dépendent par chemin.
     C'est le découpage en workspace qu'`engine-api.md` reportait.
   - Le déménagement touche le serveur en production : il passe dans un PR mécanique, sans
     changement de comportement.
2. **Le « contrat OpenAPI existant » n'existe pas encore.**
   - La porte `/v1` est conçue (`engine-api.md` §6) mais pas construite.
   - Le serveur produit le document (`utoipa`) dans `contracts/openapi.yaml`.
   - La CI échoue si le fichier commité diffère de celui produit.
3. **Pagination** : `/v1/recipes` aura un curseur (nom replié, created_at, id), jamais un décalage
   (`list_recipes` s'arrête à 500 aujourd'hui).
4. **Synchronisation** : en lecture seule, elle se réduit à rafraîchir le cache.
   - Le serveur fournit `updated_at` par recette et un `ETag`.
   - Le cœur affiche le cache d'abord, puis la version à jour.
   - Pas de résolution de conflits en v1.
5. **Les fonctions système** sont des effets exécutés par le natif. Le cœur ne sait rien du
   système.
6. **WASM** : Crux et BoltFFI savent viser le web (même cœur), mais il n'y a **pas d'interface web
   en v1**. La CI compile `domain` et le cœur pour `wasm32-unknown-unknown`, pour garder la
   compatibilité. Le document du propriétaire citait wasm-bindgen ; BoltFFI le remplace pour
   cette cible.
7. **Design tokens** : un fichier JSON (couleurs, espacements, typographie) et un petit script
   qui écrit une extension Swift et un fichier Kotlin. Pas d'outil JavaScript.

## 4. Versions (vérifiées sur crates.io les 2026-12-14 et 15)

On prend la dernière version stable sortie depuis au moins un mois ; une plus récente seulement
après un essai. On fixe les versions exactes (`=x.y.z`), car Crux et BoltFFI sont en 0.x.

| Crate / outil | Version | Remarque |
|---|---|---|
| crux_core, crux_http | =0.20.0 (2026-08-07) | confirmé à M0 ; 0.21 pas sortie au 2026-12-15 (montée volontaire, guide « Upgrading from 0.20 to 0.21 ») |
| crux_kv | 0.14.0 | seulement si un effet clé-valeur sert ; le cache passe par rusqlite |
| boltffi + boltffi_cli | =0.32.1 | confirmé à M0 avec crux 0.20 (boltffi ne dépend pas de facet) ; 0.29.3 perdait les pages de 16 Ko (ADR 1) |
| facet | =0.46.5 | celle demandée par crux_core 0.20 |
| tokio | 1.54 | pour les exécutants Rust (reqwest) |
| reqwest | 0.13 | `rustls` seulement, comme le serveur (encore en 0.12) |
| rustls-platform-verifier | 0.7 | certificats du système (Android demande une initialisation côté Kotlin) |
| rusqlite | 0.43 (`bundled`) | 0.44 sortie le 2026-12-10, trop récente |
| serde / serde_json, thiserror, tracing | 1.0, 2.0, 0.1 | `tracing` sort vers os_log et Logcat |
| cargo-ndk | 4.1 | NDK r27 ; pages de 16 Ko exigées par Google Play : rustflags pour cargo **et** `[targets.android.link] extra_args` pour le `.so` relié par boltffi (ADR 1) |

Plateformes : iOS 17 minimum, Xcode à jour sur le Mac ; Android minSdk 26, targetSdk au niveau
exigé par Google Play, Compose par son BOM. Confirmé à M0 (Xcode 27.3, SDK 36, AGP 8.13).
Décisions de M0 : `mobile/docs/adr/0001-crux-boltffi.md` et `0002-dto-ecrits-a-la-main.md`.

Docs à lire avant M0, dans le dépôt `redbadger/crux` :
- `docs/src/part-2/shell.md` (BoltFFI) ;
- `docs/src/part-3/effect-router.md` (les effets exécutés en Rust ; à préférer aux middlewares) ;
- les exemples `examples/counter-http` et `examples/counter-routing`.

Le ticket ouvert #623 signale des « rough edges » pour les apps dont les effets sont routés
vers Rust, c'est-à-dire notre cas.

## 5. Serveur

- **`/v1`** (`src/doors/api.rs`, derrière `src/doors/guard.rs`, mêmes limites et même journal que
  `/mcp`) :
  - `GET /v1/me` : langue et vue d'unités par défaut.
  - `GET /v1/recipes?cursor=&q=` : id, nom, mémo, `updated_at`.
  - `GET /v1/recipes/{id}?units=&lang=&scale=` : la fiche, comme `get_recipe`.
  - `DELETE /v1/me` : supprime le compte et tout ce qui s'y rattache (décision 3, détail sous M3).
  - Erreurs en `application/problem+json`. « Pas à vous » répond 404, jamais 403. `ETag` et `304`.
- **OpenAPI** : `utoipa`, fichier commité et vérifié en CI (section 3.2).
- **OAuth** :
  - Deux clients publics avec PKCE : `ios.json` et `android.json`, documents CIMD servis par nous
    et ajoutés à la liste autorisée.
  - La liste des ressources passe de `[/mcp]` à `[/mcp, /v1]`.
  - Retour par Universal Link (`/.well-known/apple-app-site-association`) et par App Link
    (`/.well-known/assetlinks.json`) sur `https://just-ingredients.fly.dev/app/callback`. Pas de
    schéma personnalisé.
  - Le bot annonce « 🔗 App iPhone connectée » ; `/cle` liste la connexion.
  - Bêta : `API_BETA_USERS`.

## 6. Crates Rust (`mobile/crates/`)

| Crate | Contenu | Dépend de |
|---|---|---|
| `domain` | `Recipe`, `Ingredient`, `Measure`, `UnitView`, `ScaleFactor`, conversion, échelle, découpage en parties, erreurs métier ; pur, compile en `wasm32` ; partagé avec le serveur | serde, thiserror, regex |
| `app` | le cœur Crux : DTO de `/v1` (ADR 2), `Event`, `Effect` (`Render`, `SecureStore`, `Browser`, `KeepAwake` au natif ; `Http`, `Cache`, `Random` en Rust), `Model`, `ViewModel` par écran, `update`, `view`, la session OAuth (PKCE, jeton porteur, renouvellement sur 401) ; aucune entrée-sortie ; testé sans réseau | domain, crux_core, crux_http, sha2, base64, form_urlencoded |
| `effects` | les exécutants Rust branchés sur le routeur : `Http` (reqwest, timeout 10 s, 2 nouvelles tentatives avec attente aléatoire sur 429/503 et erreurs réseau), `Cache` (rusqlite, migrations numérotées), `Random` (générateur du système) | app, reqwest, tokio, rusqlite |
| `shared` | le pont exporté par BoltFFI, le routeur d'effets, la génération des types Swift et Kotlin (`codegen`) | app, effects, boltffi |

Les DTO sont écrits à la main (quatre routes) et un test de contrat les confronte aux exemples
d'`openapi.yaml` (ADR 2). Ils vivent dans `app`, pas dans `effects` : avec crux_http, le JSON est
décodé dans le cœur. Les autres choix structurants passent en ADR dans `mobile/docs/adr/`.

## 7. Frontière FFI

- **Elle est minuscule et générée** : envoyer un événement, résoudre un effet, lire la vue.
  Les messages sont sérialisés (bincode). Les types Swift et Kotlin sont générés depuis les types
  Rust.
- **Le thread graphique n'attend jamais.** Les effets Rust tournent sur tokio ; le natif
  exécute les siens de façon asynchrone et rend le résultat au cœur.
- **Annulation** : quitter un écran envoie un événement (`Leave`) ; le cœur ignore les
  réponses périmées, chacune portant l'id de la requête.
- **Cycle de vie** : un `Core` créé au démarrage de l'app, libéré à sa fermeture.
- **Erreurs** : jamais d'exception vers le natif. Une erreur réseau ou de stockage devient un
  événement, puis un état (« hors ligne », « reconnectez-vous ») dans le `ViewModel`, avec un
  texte localisé. Les interfaces n'affichent jamais un texte d'erreur Rust brut.
- **Paniques** : aucun `unwrap` (règle du projet, et le hook pre-push la vérifie), y compris
  dans les tests et les exemples. `panic = "unwind"` dans le profil release. À M0, on vérifie
  ce que BoltFFI fait d'une panique provoquée ; s'il ne l'intercepte pas, le pont l'entoure
  d'un `catch_unwind`.

## 8. Les deux apps (`mobile/apps/`)

Mêmes écrans, chacun dans les conventions de sa plateforme :

1. **Connexion** : « Se connecter avec Telegram », puis consentement, puis retour dans l'app.
2. **Liste** : recherche en tête (envoyée au serveur ; recherche lexicale, en français), tirer
   pour rafraîchir, cache affiché d'abord, état vide, hors-ligne signalé.
3. **Fiche** : nom, mémo, ingrédients. Choix de la vue d'unités (recette, grammes, français, US)
   et mise à l'échelle (« x2 », « 4 oeufs », « d24 -> d28 »), **calculées dans le cœur, sur le
   téléphone**, donc aussi hors ligne. Recettes liées. Écran gardé allumé en option.
4. **Réglages** : langue des unités, vue par défaut, déconnexion.

Côté natif, chaque écran ne fait que dessiner le `ViewModel`, envoyer des événements et exécuter
les effets système. Pas de logique : pas de `if offline`, pas de conversion. S'y ajoutent :
- l'accessibilité VoiceOver et TalkBack (libellés, tailles de texte dynamiques) ;
- le thème sombre ;
- le français et l'anglais ;
- aucun SDK d'analyse tiers.

## 9. Construction et CI

- `boltffi pack apple` et `boltffi pack android` produisent l'XCFramework avec `Package.swift`,
  et les `jniLibs` avec les bindings Kotlin. On les enveloppe dans `scripts/build-ios.sh` et
  `scripts/build-android.sh` :
  - cibles `aarch64-apple-ios` et `aarch64-apple-ios-sim` ;
  - arm64-v8a et x86_64, alignés sur 16 Ko ;
  - module Android Library `:core` consommé par `:app` ;
  - paquet Swift local consommé par Xcode.
- `scripts/generate-bindings.sh` lance BoltFFI puis le `codegen` de Crux. Les fichiers générés ne
  sont pas commités. La CI vérifie que la CLI installée est bien la version fixée, comme le fait
  le dépôt de Crux.
- GitHub Actions, déclenchées seulement sur `mobile/**` :
  - Linux : `cargo test` (le cœur se teste entièrement là), clippy, `wasm32`, build Android.
  - macOS : build iOS. Les minutes macOS comptent ×10 dans le quota : seulement sur `main` et
    sur les étiquettes de release.
- La CI du serveur teste `domain` seul (job `domain` : tests, clippy, `wasm32`) ; la CI mobile se
  déclenche aussi sur `domain/**`.

## 10. Distribution

| | Android | iOS |
|---|---|---|
| Compte | Play Console, 25 $ une fois | Apple Developer, 99 $ par an |
| Bêta | test interne (100 testeurs, sans revue) | TestFlight (testeurs internes sans revue) |
| Public | test fermé : 12 testeurs pendant 14 jours si le compte est personnel et récent | revue de l'App Store |
| À fournir | politique de confidentialité (servie par le bot, `/privacy`), formulaire sur la sécurité des données | politique de confidentialité, « privacy nutrition label », suppression du compte possible depuis l'app (règle Apple) |

La règle d'Apple sur la suppression du compte impose `DELETE /v1/me`, ou au minimum un parcours
dans l'app qui y mène. C'est le seul point hors lecture seule (décision 3).

## 11. Risques

- **Deux outils jeunes empilés.** Crux est en 0.x et migre souvent (capabilities → commands,
  types par opération). BoltFFI a un an et seulement 2 crates publiées qui en dépendent. Parade :
  versions exactes fixées, montée volontaire, essai M0 avec repli possible vers UniFFI.
- **Le routage d'effets vers Rust est le chemin le moins rodé de Crux.** La doc prévient que
  l'ordre des effets se débogue plus difficilement, et le ticket #623 est ouvert. C'est
  l'essai M0 qui le valide.
- **Une autre façon de penser** (événements et effets au lieu d'`async`) : plus explicite, mais
  plus long à écrire au début.
- **Le déménagement de `domain` touche le serveur en production** : PR mécanique, tous les tests
  verts, release à part.
- **La connexion Telegram** dans `ASWebAuthenticationSession` ou Custom Tabs doit être essayée
  sur un vrai téléphone. Le réseau du Mac bloque Telegram : téléphone en 4G contre le staging.
- **`/health/live` suit Telegram** : Fly peut couper `/v1` si Telegram tombe longtemps.
- **Les deux stores** imposent une mise à jour au moins une fois par an. Une correction de
  `domain` n'atteint l'app qu'à sa prochaine publication.

## 12. Décisions pour le propriétaire

Prises le 2026-12-15 :
- **Crux + BoltFFI**.
- `domain` partagé entre le serveur et le mobile, en déplaçant le code actuel (M2).
- `mobile/` dans ce dépôt.

Prises le 2026-12-16 :
3. Suppression du compte depuis l'app, exigée par Apple : **`DELETE /v1/me`** (M3).
6. Durée de connexion de l'app : **30 jours**, comme les assistants (M4).

Encore ouvertes (à demander avant M11) :
4. Public : bêta (TestFlight + test interne) d'abord (recommandé), stores publics ensuite.
5. Comptes Play Console et Apple : personnels ou d'organisation (l'organisation évite le test
   fermé de 14 jours chez Google mais demande un numéro D-U-N-S).

## 13. Tâches (environ 7 à 8 semaines)

| # | Tâche | Durée |
|---|---|---|
| M0 | **Essai Crux + BoltFFI**, voir le détail sous le tableau | 3 j |
| M1 | Squelette `mobile/` (workspace, toolchain, scripts, CI Linux) | 2 j |
| M2 | `domain` : déménagement mécanique depuis le serveur, le serveur en dépend, tests verts ; release serveur | 3 j |
| M3 | `/v1` + OpenAPI + contrat commité + tests | 4 j |
| M4 | OAuth : clients iOS et Android, ressource `/v1`, Universal Links et App Links, message du bot ; release serveur | 3 j |
| M5 | Cœur `app` : événements, effets, modèles et vues des 4 écrans, tests complets sans réseau | 5 j |
| M6 | `effects` (reqwest, rusqlite, retry, curseur) + `shared` (routeur, pont, codegen) | 4 j |
| M7 | App Android : 4 écrans (rendu seulement), effets système, TalkBack | 4 j |
| M8 | App iOS : 4 écrans (rendu seulement), effets système, VoiceOver | 4 j |
| M9 | Design tokens, langues, thème sombre, des deux côtés | 2 j |
| M10 | Essais sur de vrais téléphones contre le staging, revue de code indépendante | 2 j |
| M11 | Stores : fiches, confidentialité, TestFlight et test interne | 2 j + délais de revue |

**Suivi amont (ADR 3).** Le travail est hors dépôt, dans `~/Documents/upstream/` :
- `crux_http` (`Http::get` panique sur une URL invalide) : issue redbadger/crux#730, ouverte le
  2026-12-15. Le 2026-12-16, un contributeur extérieur (Beehtrix) ouvre la PR redbadger/crux#731,
  de même forme que notre correction (branche `fix/http-no-panic-on-bad-url` du clone `crux`,
  portage 0.20 dans `crux-0.20`, sur le fork `BasileDuPlessis/crux`) : **notre PR n'est pas
  ouverte**. Commentaire posté sur #731 le 2026-12-16 (`drafts/pr-731-comment.md` : allows
  `missing_panics_doc` restés, test sur le texte de l'erreur, ligne de CHANGELOG, question d'un
  correctif 0.20.x). Le 2026-12-17, Stuart Harris (mainteneur) corrige nos remarques dans un commit, approuve et
  fusionne #731 ; #730 est fermée. Le 2026-12-18, il publie `crux_http` 0.20.1 (avec aussi #734,
  en-têtes non ASCII) et le dit sur #731 ; passé à `=0.20.1` dans `mobile/Cargo.toml` le
  2026-12-19 (M10). Depuis M5, le cœur passe par `Http::request(method, Url)`,
  qui ne panique pas : plus rien à retirer.
- Deux cas trouvés à M5 (`header` qui panique, `body_form` qui encode mal une liste de paires) :
  contournés, décrits dans l'ADR 3, rien de publié.
- BoltFFI (`deployment_target` non transmis à cargo) : brouillon
  `drafts/boltffi-deployment-target.md`. Le propriétaire a choisi de ne pas le publier pour
  l'instant (2026-12-15).

**M10 en détail (fait sur Android le 2026-12-22).** Revue de code indépendante, puis essais
sur un vrai téléphone (Pixel 10 Pro, en 4G) contre le staging. Le propriétaire n'a pas encore
d'iPhone ni de compte Apple payant : les essais iOS (VoiceOver, vraie connexion Telegram,
Universal Links) attendent, l'iOS ne passe que par le test d'interface du simulateur.
- **Revue** (commit `2618903`) : une « époque » de session dans le cœur, incrémentée à chaque
  connexion et déconnexion, jette les réponses `/v1` et les renouvellements de jeton d'un compte
  précédent ; un point de jeton occupé répond aux requêtes en attente (suppression et recherche
  ne restent plus bloquées). Cache : `secure_delete` et troncature du WAL à l'effacement.
  Android : une erreur passagère du Keystore ne supprime plus la session. iOS : une session du
  trousseau laissée par une installation précédente est oubliée au premier lancement.
- **Essais réussis** : vraie connexion Telegram et retour par App Link, liste, recette (échelle,
  vue US, liens), hors ligne, rechargement, TalkBack, déconnexion, suppression du compte
  (seulement les données du staging : rien côté Telegram).
- **Rechargement** (demandé par le propriétaire, commit `6ecf96c`) : `RefreshRecipe` (tirer
  pour recharger une recette), `Online` (le shell signale chaque nouveau réseau ; le cœur ne
  recharge que ce qui était hors ligne), `Resume` recharge aussi les recettes ouvertes,
  `RecipeView.refreshing`. Cœur, Android et iOS.
- **Bogue trouvé sur le téléphone** (commit `d25d6f6`) : depuis `crux_http` 0.20.1, un 304
  arrive en `Ok` au corps vide et non plus en erreur ; le cœur y voyait une recette illisible
  (« Une erreur est survenue ») à chaque rechargement d'une recette inchangée. Les tests du 304
  ne vérifiaient pas l'absence de bandeau. Garde-fous (commits `7b187de`, `b488abb`) : le test
  `each_server_answer_shows_what_it_means` (une ligne par statut, à travers `crux_http`), le
  faux serveur envoie un `ETag` et répond 304, le test d'interface iOS tire pour recharger et
  vérifie qu'aucun bandeau (`banner`) n'apparaît ; règle de mise à jour des dépendances dans
  `mobile/CLAUDE.md`. Les deux tests échouent sans la correction.
- **Ce que le staging apprend** : un APK installé pendant que le staging est arrêté ne vérifie
  pas son App Link (la connexion finit sur la page « retournez dans l'app ») ; le remettre dans
  Réglages > Apps > Ouvrir par défaut, ou réinstaller. L'arrêt nocturne du staging part souvent
  vers 08 h 20 UTC. Sans adb (Defender du Mac), l'APK passe par Google Drive, sans Logcat.
- **Pour M11** : un garde-fou contre une bibliothèque `--dev-http` dans un build de release ;
  pas de test d'interface Android automatique (le 304 n'y est gardé que par le test du cœur) ;
  des messages d'erreur plus parlants que « Une erreur est survenue » (au choix du propriétaire).

**M9 en détail (fait dans le code le 2026-12-19).** Jetons, langues, thème sombre et icône,
des deux côtés. Choix du propriétaire (2026-12-19) : accent **vert herbe** `#2E7D32`, **toujours
la couleur de marque** (pas les couleurs du fond d'écran d'Android 12+), une icône simple dessinée
en vecteur, remplaçable avant M11.
- **Jetons** : `mobile/design/tokens.json` (schéma Material 3 clair et sombre tiré du vert,
  espacements, taille de la colonne des mesures, rôles de texte rattachés aux styles de chaque
  plateforme pour garder les tailles dynamiques). `scripts/gen-tokens.py` (Python, bibliothèque
  standard) écrit `Tokens.swift`, les couleurs de `Assets.xcassets` (`AccentColor`, `Banner`,
  `OnBanner`, `Error`), `ui/Tokens.kt` et `res/values{,-night}/tokens.xml`. Fichiers commités ;
  la CI (job `core`) vérifie qu'ils sont à jour (`--check`). Toutes les paires de couleurs
  passent 4,5:1 (WCAG AA).
- **iOS** : l'accent est la teinte globale (`ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME`) ;
  les fonds restent ceux du système (listes groupées), seuls bandeau, accent et erreur viennent
  des jetons. **Android** : le schéma entier, la fenêtre prend le fond des jetons avant Compose
  (pas d'éclair blanc en sombre).
- **Icône** : `scripts/gen-icon.py` dessine une liste d'ingrédients (trois puces et lignes
  blanches sur le vert) : vecteur adaptatif Android avec couche monochrome (icônes à thème
  d'Android 13+), PNG 1024 px pour iOS (`AppIcon`). Même `--check` en CI.
- **Langues** : le cœur reçoit la langue que la plateforme a choisie pour les libellés, et non
  la première langue du téléphone (téléphone en allemand puis français : libellés français, le
  cœur disait anglais). Android : ressource `core_locale` (`en`, `fr`) ; iOS :
  `Bundle.main.preferredLocalizations`. Nouvel événement `SetLocale` (test
  `the_texts_follow_a_language_changed_while_the_app_runs`) : Android recrée l'activité quand
  la langue change (téléphone ou réglage par app) et l'envoie ; iOS termine l'app, `Start` suffit.

**M8 en détail (fait dans le code le 2026-12-18).** L'app iOS `mobile/apps/ios` : un projet
XcodeGen (`project.yml` ; le `.xcodeproj` est généré, jamais commité) qui consomme les deux
paquets Swift locaux de `generated/` (`Shared` : la bibliothèque et son FFI ; `App` : les types du
cœur). SwiftUI, iOS 17.4 au minimum. Essayée sur le simulateur contre `scripts/fake-server.py`,
par un test d'interface (`scripts/test-ios-ui.sh`). Ce que l'écriture a fixé :
- **Coquille** (`Core.swift`) : `@Observable`, sur le fil principal. Les lots d'effets sont
  toujours repostés sur la file principale (un `ShellBridge` tient le cœur en référence faible).
  Différence avec Android : la vue est relue juste après chaque `update` et `resolve`, pas
  seulement au `Render` suivant. Sans cela, une liaison SwiftUI (l'alerte de suppression, la pile
  de navigation) revoit pendant un tour l'état qu'elle vient de quitter.
- **SecureStore** : un élément du Trousseau (`kSecClassGenericPassword`),
  `AfterFirstUnlockThisDeviceOnly` (ni sauvegarde restaurée ailleurs, ni Trousseau iCloud), sur
  une seule file. Le Trousseau refuse une app non signée (-34018) : sur le simulateur, l'app est
  signée pour tourner localement, sans équipe. `KeepAwake` : `isIdleTimerDisabled`. Données :
  Application Support/core, exclu de la sauvegarde.
- **Connexion** : `webAuthenticationSession.authenticate` (SwiftUI) avec un retour
  `.https(host:path:)` sur `/app/callback` (d'où iOS 17.4), session partagée avec Safari (la
  connexion Telegram déjà faite resservira). iOS demande d'abord « JustIngredients souhaite
  utiliser … pour se connecter ». Fermer la feuille répond `Cancelled`. Droits : `applinks` et
  `webcredentials` sur l'hôte du serveur. En debug seulement, un retour `http://` (faux serveur)
  passe par le schéma `jidev` : le faux `/oauth/authorize` y redirige directement, la connexion
  se fait sans geste manuel, en session éphémère (iOS signale le http comme déprécié dans
  ASWebAuthenticationSession).
- **Identité** : bundle id `com.justingredients.app` (comme Android, à confirmer avant M11).
  Debug → staging, Release → production ; `xcodebuild SERVER=http://127.0.0.1:8787` pointe le
  debug sur le faux serveur (bibliothèque construite avec `build-ios.sh --dev-http`).
  `DEVELOPMENT_TEAM` vide jusqu'au compte Apple (M11).
- **Navigation** : `NavigationStack` dont le chemin est tiré de la pile du cœur ; un retour
  (bouton ou glissement) envoie un `LeaveRecipe` par recette quittée. Les réglages sont un état
  de la coquille, poussés sur la même pile.
- **Textes** : catalogue `Localizable.xcstrings` (anglais en source, français), mêmes libellés
  qu'Android. « French » est aussi une langue : la vue d'unités a sa clé `units.french`
  (« Françaises »).
- **VoiceOver** : titres de section, ligne d'ingrédient en un seul élément (« converti » en
  valeur), messages du cœur annoncés (`AccessibilityNotification.Announcement`), tailles de
  texte dynamiques (mesure au-dessus du nom quand la ligne ne tient plus). Le test a trouvé un
  champ d'échelle sans nom (le texte d'exemple n'en est pas un) : il est nommé par son libellé.
- **Construction** : `build-ios.sh` vide `generated/` avant de construire (une ancienne
  disposition de boltffi y avait laissé une deuxième copie des bindings). Simulateur arm64
  seulement (`EXCLUDED_ARCHS` x86_64), comme la bibliothèque.
- **Test d'interface** (`JustIngredientsUITests`) : connexion, liste, fiche (échelle x2, vue US),
  recette liée, retours, réglages, déconnexion ; une minute environ. Contre le faux serveur, la
  feuille est éphémère (debug seulement) : pas de demande du système, rien à toucher dans
  SpringBoard.
- **Taille** : l'app release pour appareils (arm64) fait 11 Mo, presque tout l'exécutable
  (la bibliothèque Rust liée statiquement).
- **CI** : job `ios` (macOS, poussées sur `main` seulement) : bibliothèque, app debug pour le
  simulateur et release pour les appareils, sans signature. Le test d'interface reste sur le Mac.

Reste, hors de portée du simulateur :
- **Universal Links** : `APP_APPLE_IDS` (`TEAMID.com.justingredients.app`) sur le staging puis la
  production, une fois le compte Apple ouvert, **avant** le premier build TestFlight (le CDN
  d'Apple garde le 404 en cache). Sans lui, le retour `https` n'aboutit pas.
- **VoiceOver** à la voix et la vraie connexion Telegram : sur un vrai iPhone, à M10.
- Icône, couleurs et thème : faits à M9.

**M7 en détail (fait dans le code le 2026-12-17).** L'app Android `mobile/apps/android` : un
module `:core` (la bibliothèque Rust et les types générés, depuis `generated/`) et `:app`
(Compose, Material 3). Essayée sur l'émulateur : contre la production (build release, R8) pour le
TLS, contre `scripts/fake-server.py` pour les écrans connectés. Ce que l'écriture a fixé :
- **TLS** : `rustls-platform-verifier` (le magasin de certificats du système), initialisé par
  `Tls.init(context)` dans `Application.onCreate`, avant le cœur. C'est une fonction JNI simple
  dans `shared/src/android.rs` (BoltFFI ne transporte pas d'objet JVM), sous le `catch_unwind`
  de `jni`. Sa partie Kotlin (`org.rustls:rustls-platform-verifier`) vient du dépôt Maven des
  mainteneurs sur GitHub, limité à ce groupe ; sa version est lue dans `Cargo.lock`. Écarté :
  `webpki-roots` (racines figées dans l'app, sans les CA du système).
- **Journaux** : seuls `app`, `effects` et `shared` journalisent sous `warn` (debug en build de
  dev, info en release). Sans filtre, hyper et h2 écrivaient chaque trame dans Logcat.
- **Coquille** (`Core.kt`) : les lots d'effets sont toujours repostés sur le fil graphique.
  `SecureStore` : clé AES-GCM du Keystore, fichier `session.bin` dans `noBackupFilesDir`, sur un
  seul fil (l'ordre demandé) ; un fichier illisible est effacé, la personne se reconnecte.
  `KeepAwake` : `FLAG_KEEP_SCREEN_ON`. Sauvegarde désactivée (`allowBackup=false` et règles
  Android 12+).
- **Connexion** : Custom Tabs, retour par App Link sur `https://{hôte}/app/callback`
  (`autoVerify`, activité `singleTask`). Un onglet fermé sans retour répond `Cancelled` au
  `onResume` suivant ; l'onglet ne compte comme ouvert qu'après la pause de l'activité.
- **Cœur** : un code échangé sans réseau dit « Pas de réseau » (avant : « La connexion n'a pas
  abouti »), test `a_code_traded_without_network_says_so`.
- **Identité** : `applicationId` `com.justingredients.app` (à confirmer avant M11 : il ne
  change plus une fois sur Play). Debug → staging, release → production ; `-Pserver=` pointe le
  debug sur le faux serveur (bibliothèque construite avec `build-android.sh --dev-http`).
- **Navigation** : la pile des recettes est celle du cœur (retour = `LeaveRecipe`) ; seul
  l'écran des réglages est un état de la coquille.
- **Textes** : les libellés fixes sont des ressources (`values`, `values-fr`), les états
  viennent du cœur. Thème : Material 3, sombre ; à M9, les couleurs des jetons remplacent
  celles du téléphone.
- **Tailles** : APK release 16 Mo pour deux ABI ; `libshared.so` arm64 strippé 6,9 Mo,
  `classes.dex` 2,3 Mo.
- **CI** : le job `android` construit aussi l'app (debug et release).

Reste, hors de portée de l'émulateur :
- **App Links sur le staging** : `APP_ANDROID_PACKAGE=com.justingredients.app` et
  `APP_ANDROID_CERT_SHA256` = l'empreinte de la clé debug du Mac (`keytool -list -v -keystore
  ~/.android/debug.keystore`). Sans elles, le retour de connexion s'ouvre dans l'onglet (page
  « retournez dans l'app ») au lieu de l'app. En production : la clé d'envoi, à M11.
- **TalkBack** : libellés, titres, régions annoncées et contrôles fusionnés sont posés ; le
  parcours à la voix se fait sur un vrai téléphone à M10, avec la vraie connexion Telegram.
- La langue du téléphone est lue au lancement (`Start`) ; un changement pendant que l'app
  tourne est suivi depuis M9 (`SetLocale`).

**M6 en détail (fait dans le code le 2026-12-17).** `effects` et le routeur de `shared`, testés
sur Linux sans réseau (`cargo test -p effects -p shared` : 29 + 3 tests, boucle locale et fichiers
temporaires). Ce que l'écriture a fixé :
- **Les exécutants ne connaissent pas Crux** : une opération et un rappel `done`, appelé une fois,
  depuis un fil d'arrière-plan, jamais dans l'appel qui a demandé l'effet. Le routeur
  (`shared/src/router.rs`, hors FFI, donc testable) relie `done` au cœur (`ResolveSink`), sous
  `catch_unwind`. Une tâche qui panique répond quand même (erreur réseau, `Failed`, pas d'octets) :
  le cœur ne reste jamais en attente.
- **HTTP** (reqwest, rustls) : 10 s par essai, pas de redirection suivie, `https://` seulement
  (sauf la fonctionnalité `dev-http` de `shared`, qui l'active aussi dans le cœur). Deux nouveaux
  essais, attente aléatoire 0,5–1 s puis 1–2 s : sur 429 et 503 pour toute méthode (`Retry-After`
  suivi s'il fait au plus 5 s, sinon rendu au cœur, « occupé ») ; sur erreur réseau ou délai
  dépassé **pour `GET` seulement** : un renouvellement de jeton arrivé au serveur a fait tourner le
  jeton de renouvellement, et une suppression de compte ne se rejoue pas.
- **Cache** (rusqlite, `cache.sqlite3`) : un fil possède la connexion et prend les opérations dans
  une file, donc dans l'ordre demandé. Migrations numérotées par `PRAGMA user_version`. Recettes
  et réglages en JSON. Un fichier illisible, ou écrit par une app plus récente, est effacé et
  refait ; à défaut, cache en mémoire pour la session. Une ligne qui ne se décode plus compte
  comme absente.
- **Random** : `getrandom`, au plus 1024 octets ; rien en cas d'échec (le cœur refuse alors la
  connexion).
- **FFI** : `CoreFfi::new(shell, data_dir)`. Le natif donne un dossier propre à l'app, hors
  sauvegarde (iOS : Application Support exclu de la sauvegarde ; Android : `noBackupFilesDir`) ;
  vide, le cache reste en mémoire. `process_effects` peut être appelé depuis n'importe quel fil :
  le natif repasse sur le fil graphique.
- **À faire à M7 (Android)** : le `rustls` de reqwest 0.13 vérifie les certificats avec
  `rustls-platform-verifier`, qui demande sur Android une initialisation JNI
  (`rustls_platform_verifier::android::init_hosted` avec le `Context`) et sa bibliothèque Maven.
  Sans elle, chaque requête échoue (panique interceptée, « hors ligne »). Autre option : les
  racines `webpki-roots` sur Android seulement.
- **Tailles** : `libshared.so` non strippé passe de 14,8 Mo (M0) à 17,3 Mo (arm64) avec reqwest,
  rustls (aws-lc-rs) et SQLite ; la taille livrée se mesure à M7. Les deux constructions (Android,
  iOS) passent.

**M5 en détail (fait dans le code le 2026-12-17).** Le cœur `mobile/crates/app`, 42 tests sans
réseau (`cargo test -p app`), contrat compris. Ce que la lecture du code a changé au plan :
- **La fiche hors ligne demandait deux choses au serveur** (commit `a12ead6`, additif, release
  serveur à venir avec la prochaine) : la règle des mesures des fiches, scalées ou non, passe de
  `engine::recipes::build_view` à `domain::unit_view::show_card_measure` (une seule
  implémentation), et `RecipeView` dit `english_recipe` (la vue « recette » nomme ses unités dans
  la langue de la recette, que le texte de la photo seul permet de savoir). Le téléphone ne lit
  que `stored` et calcule la vue et l'échelle lui-même ; face à un serveur plus ancien, il devine
  la langue par les noms d'ingrédients.
- **La session est dans le cœur, pas dans `effects`** : jetons dans le modèle, gardés par
  `SecureStore` (Keychain, Keystore) ; sur un 401, un seul renouvellement pour toutes les requêtes
  refusées, renvoyées ensuite avec le nouveau jeton ; un renouvellement refusé ou un second 401
  termine la session (« reconnectez-vous ») ; sans réseau, on reste connecté hors ligne. PKCE et
  `state` sont faits dans le cœur à partir d'un effet `Random` (exécuté en Rust à M6) ; `iss` est
  vérifié au retour (RFC 9207). Tout se teste ainsi sans réseau.
- **Effets** : au natif `Render`, `SecureStore`, `Browser` (URL d'autorisation, retour sur
  `/app/callback`), `KeepAwake` ; en Rust `Http`, `Cache`, `Random`. Les quatre premiers gardent
  les mêmes indices dans l'enum FFI de `shared` (bincode). Jusqu'à M6, `shared` laisse les trois
  derniers sans réponse (journalisé).
- **Le cache (contrat de M6, `ops.rs`)** : opérations typées (`Load`, `SaveProfile`,
  `SaveSettings`, `SaveList`, `LoadRecipe`, `SaveRecipe`, `DeleteRecipe`, `Clear`),
  **exécutées dans l'ordre demandé** : une nouvelle connexion envoie `Clear` avant toute écriture
  du nouveau compte. `SaveList` retire les fiches qui ne sont plus dans la liste.
- **Écrans** (`view.rs`) : `Screen` (démarrage, connexion, recettes), la liste (recherche filtrée
  sur le téléphone pendant la frappe, envoyée au serveur à la validation, sur le téléphone hors
  ligne), une **pile** de fiches au-dessus de la liste (une recette liée s'ouvre par-dessus, au
  même facteur, comme dans le bot), les réglages (langue des mesures et vue par défaut, choix du
  téléphone ou du compte ; écran allumé ; déconnexion ; suppression du compte avec confirmation).
  Les textes d'état et d'erreur sont en français ou en anglais selon la langue du téléphone
  (`texts.rs`) ; les libellés fixes restent aux apps (M9).
- **Réglages locaux** : `/v1` n'a pas d'écriture du profil ; les choix faits sur le téléphone
  restent sur le téléphone (`Settings`), le compte donne la valeur par défaut.
- **Déconnexion** : jetons et cache effacés. Pas de révocation côté serveur (pas de point de
  révocation) : les jetons expirent seuls, `/cle` les révoque.
- **Configuration** : l'app donne au démarrage l'origine du serveur (prod ou staging), la
  plateforme et la langue du téléphone. `https://` seulement, sauf la fonctionnalité `dev-http`
  (builds de développement).
- **Deux défauts de `crux_http` contournés** (ADR 3) : `header` panique sur une valeur invalide,
  `body_form` encode mal une liste de paires (corps du jeton écrit avec `form_urlencoded`).
- Test de contrat : fabriqué depuis les schémas, faute d'exemples dans le contrat (ADR 2).

**M3 en détail (fait dans le code le 2026-12-16).** Ce que la lecture du code change au plan :
- **Aucune suppression de compte n'existe** : ni le bot ni le moteur ne suppriment un utilisateur
  (`database-design.md` : « users are never deleted »), et `recipes.telegram_id` et
  `ingredients.user_id` n'ont pas de `ON DELETE CASCADE`. `DELETE /v1/me` est donc neuf.
- **`recipes` n'a pas d'`updated_at`** : migration 18.

Le travail, dans l'ordre (un commit par point, tests verts à chaque fois) :
1. **Migration 18 `recipes_updated_at`** : `recipes.updated_at TIMESTAMPTZ NOT NULL DEFAULT
   now()`, rempli d'abord avec `created_at`. Il est tenu à jour par des triggers Postgres sur
   `recipes` (UPDATE), `ingredients` (INSERT, UPDATE, DELETE) et `recipe_links`. Les triggers
   couvrent toutes les écritures, même celles qui ne passent pas par `engine::writes`.
   `schema.rs` est mis à jour.
2. **Moteur** :
   - `engine::account::delete(pool, owner)` supprime tout dans une transaction : ingrédients,
     recettes (les liens partent en cascade), `chat_messages`, `dialogues`, `user_photo_days`,
     `photo_imports`, `oauth_requests`, puis la ligne `users`. Les clés, les grants et les
     événements partent en cascade.
   - Si la personne écrit de nouveau au bot, elle revient comme un nouvel utilisateur.
   - Le moteur donne aussi une liste paginée : le curseur suit l'ordre du bot
     (`compare_names`, `created_at`, `id`). C'est un jeton opaque en base64url, jamais un
     décalage. 100 recettes par page.
3. **Porte `src/doors/api.rs`**, derrière son propre `Guard` (door `"v1"`, mêmes `Limits`, même
   journal) :
   - `GET /v1/me` → `{ lang, unit_view }`.
   - `GET /v1/recipes?cursor=` → `{ recipes: [{ id, name, memo, updated_at }], next_cursor }`.
     Avec `?q=`, ce sont les résultats de la recherche du bot, dans l'ordre du classement, sans
     pagination.
   - `GET /v1/recipes/{id}?units=&lang=&scale=` → le `RecipeView`. L'`ETag` est l'empreinte
     SHA-256 du corps. `If-None-Match` donne un `304`.
   - `DELETE /v1/me` → `204`. Il demande un nouveau scope, **`account:delete`**, que seuls les
     clients mobiles recevront (M4). Ni une clé `/cle` ni un assistant MCP ne peuvent donc
     supprimer un compte. En M3, seuls les tests l'appellent.
   - Les erreurs sont en `application/problem+json`. « Pas à vous » répond 404.
   - En M3, seules les clés personnelles sont acceptées. L'OAuth sur `/v1` arrive en M4 (une
     ressource de plus).
4. **OpenAPI** (`utoipa` 6.0.0, publiée le 2026-09-22, la dernière ; fonction `yaml`) :
   - `contracts/openapi.yaml` est commité et servi à `/v1/openapi.json`.
   - Le test `openapi_contract_is_current` compare le fichier au document produit ; avec
     `UPDATE_CONTRACT=1`, il réécrit le fichier. La CI existante échoue donc s'ils diffèrent, sans
     étape nouvelle.
5. **Tests** (`tests/api_tests.rs`, sur la base jetable) :
   - chaque route, une recette d'un autre utilisateur (404), sans jeton (401), avec le mauvais
     scope (403 sur `DELETE`) ;
   - la pagination sur plus d'une page ;
   - l'`ETag` et le `304` ;
   - après `DELETE /v1/me`, plus aucune ligne de l'utilisateur dans aucune table ;
   - `updated_at` qui bouge quand on renomme une recette, change un ingrédient ou modifie un
     lien.
6. **Docs** : `database-design.md` (migration 18, suppression), `engine-api.md` §6, `mcp.md`
   (le scope). La release attend M4 (« M3 et M4 ensemble »).

Fait comme prévu, avec ces précisions :
- Les types du moteur (`RecipeView`, `PageEntry`, `Profile`…) portent leur schéma
  (`utoipa::ToSchema`) : le contrat décrit ce qui est vraiment envoyé, sans DTO en double.
  `UnitView` vient de `domain`, qui ne dépend pas d'utoipa : son schéma est construit depuis
  `UnitView::ALL` (`recipes::unit_view_schema`).
- Le guard a une option `with_problems` : sur `/v1`, ses refus (401, 413, 429, 503, 504) sont
  aussi en `problem+json`. `/mcp` garde ses refus en texte. Les codes stables sont `unauthorized`,
  `insufficient_scope`, `not_found`, `invalid_request`, `scale_refused`, `too_large`,
  `rate_limited`, `busy`, `timeout` et `unavailable`.
- La version du document est `"1"`, pas celle du paquet : une release ne change pas le contrat.
- `Cache-Control: private, no-cache` sur les réponses avec `ETag`.
- Les messages déjà envoyés par le bot dans le chat Telegram restent après `DELETE /v1/me` (le
  bot ne peut plus supprimer ceux de plus de 48 h).
- Les tests : `tests/api_tests.rs` (7), `engine_tests` (suppression, pages), `db_tests`
  (triggers).

Écarté : `GET /v1/convert` (`engine-api.md` §6), dont l'app n'a pas besoin, car la conversion se
fait sur le téléphone avec `domain`.

**M4 en détail (fait dans le code le 2026-12-16, commit `6fcb5af`).** Ce que la lecture du code change au plan :
- La liste des clients (`doors/oauth/clients.rs`) est figée et ne connaît qu'une ressource
  (`/mcp`). Les ids des clients mobiles dépendent de l'hôte (staging ou prod) : la liste est
  construite depuis l'hôte, avec pour chaque client **sa** ressource et **ses** scopes.
- Les identifiants des apps (Team ID Apple et bundle id, package Android et empreinte de la clé
  de signature) ne seront connus qu'à M7, M8 et M11 : ils viennent de variables d'environnement.
  Sans elles, les fichiers `.well-known` répondent 404.

Le travail, dans l'ordre (un commit par point, tests verts à chaque fois) :
1. **Clients par hôte et par ressource** : `ios` et `android`, ids
   `https://{hôte}/app/ios.json` et `/app/android.json` (documents CIMD servis à ces adresses,
   `token_endpoint_auth_method: none`), retour unique `https://{hôte}/app/callback`. Leur
   ressource est `/v1`, leurs scopes `recipes:read` et `account:delete`, jamais
   `recipes:write`. Les assistants gardent `/mcp` et ne peuvent pas demander `account:delete`.
   Une ressource qui n'est pas celle du client est refusée (`invalid_target`).
2. **Ressource `/v1`** : son document RFC 9728 (`/.well-known/oauth-protected-resource/v1`), le
   guard de `/v1` accepte les jetons OAuth de cette ressource et son 401 porte le
   `WWW-Authenticate` qui y mène. Un jeton `/mcp` est refusé sur `/v1`, et l'inverse.
3. **Page de consentement des apps** : pas de case « écriture », la phrase dit que l'app lit les
   recettes et peut supprimer le compte à la demande de la personne.
4. **Universal Links et App Links** : `/.well-known/apple-app-site-association` (`applinks` sur
   `/app/callback`, `webcredentials` pour `ASWebAuthenticationSession`) depuis
   `APP_APPLE_IDS`, `/.well-known/assetlinks.json` depuis `APP_ANDROID_PACKAGE` et
   `APP_ANDROID_CERT_SHA256`. `/app/callback` ouvert dans un navigateur (app absente) montre
   une page « retournez dans l'app », sans journaliser le code.
5. **Bot** : « 🔗 App iPhone connectée » (ou Android) à la connexion ; `/cle` liste les apps
   avec les assistants.
6. **Tests** (`tests/oauth_tests.rs`) : le parcours complet du client iOS jusqu'à `GET /v1/me`
   et `DELETE /v1/me`, les jetons croisés refusés, un assistant qui demande `account:delete`,
   les fichiers `.well-known`.
7. **Docs** (`oauth.md`, `mcp.md`, `deployment.md` pour les variables) ; release M3 et M4.

Fait comme prévu, avec ces précisions :
- Les apps reçoivent toujours `recipes:read` et `account:delete`, quoi qu'elles demandent :
  le moteur reconnaît leur demande à `account:delete` et n'y ajoute jamais l'écriture.
- Les fichiers `.well-known` des apps et `/app/callback` ne sont servis que si la connexion
  Telegram est configurée (comme le reste d'OAuth).
- Les tests de performance (`performance_tests`) échouent sur une base jetable vide : ils
  supposent un schéma déjà créé. Sans rapport avec M4.

**M2 en détail (code fait le 2026-12-15).** Arborescence du dépôt, à l'image de la cible
(une base commune, l'app Telegram sur Fly, deux apps mobiles) :

```text
domain/       règles métier, crate autonome : testé seul, compile en wasm32
server/       l'app Telegram + MCP + /v1 (Cargo.toml, src, tests, migrations, locales, config,
              .sqlx, deploy/ avec Dockerfile et fly.toml, scripts/ de déploiement, docs/)
mobile/       workspace du cœur Rust (crates/app, effects, shared) et apps/ios, apps/android
contracts/    openapi.yaml (M3), le contrat entre server et mobile
scripts/      outils du dépôt : check-unwraps.sh, hooks/ (pre-push : domain puis server)
```

- Deux workspaces Cargo (`server`, `mobile`) : profils de compilation et versions figées
  différents. `domain` n'appartient à aucun ; il garde les lints du serveur, pas le jeu
  `pedantic` du mobile.
- Déplacés tels quels dans `domain` : `units`, `conversion`, `unit_view`, `recipe_parts`,
  `text_processing` (`MeasurementMatch`), `engine/scaling.rs` (devenu `domain::scaling`) et
  `validation`. En plus du §3.1, car ces fichiers les appellent : `ValidationError` (avec
  `l10n_key`), `format_quantity` (venu d'`extraction::mapping`) et, dans un nouveau module
  `text`, `fold`, `singular`, `query_words` et `compare_names` (venus de `search`, qui garde la
  recherche et `SearchableRecipe`, liés à chrono).
- Les fonctions de `domain::validation` refusent avec `ValidationError` ; `server/src/validation.rs`
  garde les mêmes signatures (`AppError`) en appelant `domain`, et `From<ValidationError> for
  AppError` est ajouté. Le serveur réexporte les modules sous leurs anciens chemins
  (`pub use domain::units` dans `lib.rs`, `pub use domain::scaling` dans `engine`) : aucun
  appel du serveur ne change. `app` (mobile) dépend déjà de `domain`.
- L'image Docker se construit depuis la racine (`-f server/deploy/Dockerfile .`), avec
  `server/` et `domain/` seulement (`.dockerignore`). La CI serveur tourne dans `server/`
  (`working-directory`), plus un job `domain`. Le test des clés de langue lit aussi
  `../domain/src`. Dependabot cargo : `/server`.
- Dans les specs, les chemins `src/…`, `tests/…`, `migrations/…` du serveur s'entendent
  désormais sous `server/`.
- Reste : la release serveur (le propriétaire approuve).

**M1 en détail (fait le 2026-12-15).** Workspace `mobile/` à part (`mobile/README.md`) :
`app` (un événement `Start`, l'effet `Render`, un test), `effects` (vide jusqu'à M6), `shared`
(pont BoltFFI repris du spike : `catch_unwind`, journaux os_log et Logcat, `codegen`). Écarts au
plan :
- pas de `rust-toolchain.toml` propre : celui de la racine (1.99) sert aux deux workspaces, ce qui
  garde `domain` identique pour le serveur et le mobile ;
- `scripts/check-boltffi.sh` (CLI = crate), et `build-android.sh` vérifie l'alignement sur 16 Ko
  de chaque `.so` (le défaut bloquant de M0) ;
- paquet Kotlin et sous-système os_log : `com.justingredients.core`. L'identifiant des apps
  (bundle id, applicationId) reste à choisir à M7 et M8 ;
- `mobile/deny.toml` : mêmes règles que le serveur ; bincode 1 et proc-macro-error ignorés
  (non maintenus, sans faille, tirés par crux_core 0.20) ;
- la CI du serveur tourne toujours sur tout commit, `mobile/**` compris : le déploiement en
  production exige un « Build and Test » vert sur le commit de tête de `main`. Un filtre de
  chemins demande d'abord de changer cette règle.

**M0 en détail (fait, tag `spike-m0`).** Dans `mobile/spike/`, jeté ensuite :
- un écran « liste de recettes » dont les effets `Http` (reqwest, contre un faux serveur local)
  et `Cache` (rusqlite) passent par le routeur en Rust, et dont `Render` va au natif ;
- le même écran en SwiftUI sur un simulateur iPhone et en Compose sur un émulateur Android ;
- à mesurer : une panique provoquée, une réponse arrivée après avoir quitté l'écran, la taille
  de l'APK et de l'app iOS, la quantité de Swift et de Kotlin écrite à la main, le confort de
  débogage ;
- en sortie : ADR 1 (Crux + BoltFFI, ou repli sur UniFFI seul), ADR 2 (DTO écrits à la main),
  versions confirmées.

Les releases serveur (M2, puis M3 et M4 ensemble) suivent l'habitude : je les déclenche, le
propriétaire approuve.

## 14. Exemple : la fiche d'une recette (esquisse, non compilée)

```rust
pub enum Event {
    OpenRecipe(i64), SetUnits(UnitView), SetScale(String),          // du natif
    CacheLoaded(Option<Recipe>),                                    // réponses aux effets
    Fetched(crux_http::Result<crux_http::Response<Recipe>>),
}

#[effect(facet_typegen)]
pub enum Effect { Render(RenderOperation), Http(HttpRequest), Cache(CacheOp) }

fn update(&self, event: Event, model: &mut Model) -> Command<Effect, Event> {
    match event {
        Event::OpenRecipe(id) => {                       // cache ET serveur, en parallèle
            model.loading = true;
            let cache = Command::request_from_shell(CacheOp::Get(id)).then_send(Event::CacheLoaded);
            let fetch = Http::get(format!("{API}/v1/recipes/{id}"))
                .expect_json().build().then_send(Event::Fetched);
            render().and(cache).and(fetch)
        }
        Event::CacheLoaded(found) => { if model.recipe.is_none() { model.recipe = found; } render() }
        Event::Fetched(Err(_)) => { model.loading = false; model.offline = true; render() }
        Event::SetUnits(u) => { model.units = u; render() }          // calcul pur : aucun effet
        // …
    }
}
```

Test : on envoie `OpenRecipe(42)`, on répond au `CacheOp::Get(42)` avec une tarte, au GET par
« pas de réseau », et on vérifie que la vue montre la tarte avec le bandeau « Hors ligne ». Côté
SwiftUI et Compose, l'écran lit `core.view` et appelle `core.update(.openRecipe(id))`, rien
d'autre.

## Annexe : options écartées

- **UniFFI seul** (plan du 2026-12-14) : des services Rust `async` exposés à Swift et à Kotlin,
  avec l'état des écrans dans deux ViewModels natifs. Plus direct et plus mûr, mais plus de code
  en double et des tests qui demandent un faux serveur. **C'est le repli si M0 échoue.**
- **A. Android seul, en Kotlin** : sans iPhone, et les règles métier écrites une seconde fois.
- **B. Mini App Telegram** : la moins chère (environ 2 semaines), mais une WebView et pas de
  hors-ligne.
- **C. Site installable (PWA)** et **D. Rust tout-en-un (Dioxus, Leptos + Tauri)** : l'affichage
  passe par une WebView, interdite par l'architecture cible.
