# ADR 2 — DTO de l'API `/v1` écrits à la main, vérifiés contre `openapi.yaml`

- Statut : accepté (2026-12-15)
- Date : 2026-12-15
- Concerne : `mobile/crates/app`, `mobile/contracts/openapi.yaml`, la porte `/v1` du serveur

## Contexte

L'app lit quatre routes (`GET /v1/me`, `GET /v1/recipes`, `GET /v1/recipes/{id}`, plus
`DELETE /v1/me` si la décision 12.3 est prise). Le serveur produira `openapi.yaml` avec `utoipa`
(plan, §3.2 et §5). Il faut des types Rust côté mobile pour lire les réponses.

Constat de M0 : avec Crux, **le JSON est décodé dans le cœur**, pas dans l'exécutant HTTP.
`Http::get(url).expect_json::<T>()` (crux_http) envoie la requête au routeur, qui la passe à
reqwest et rend les octets ; c'est le cœur qui désérialise. Les DTO vivent donc dans `app`
(ou dans une petite crate dont `app` dépend), et non dans `effects` comme le disait le §6 du
plan.

## Options

1. **Client généré depuis OpenAPI** (progenitor, openapi-generator).
   Écarté : ces générateurs produisent un client qui fait lui-même ses requêtes (reqwest,
   `async`). Le cœur Crux ne fait aucune entrée-sortie : il demande un effet. On ne garderait
   que les types, sur des milliers de lignes générées, avec un outil de plus à fixer en version.
2. **Crate de types partagée entre le serveur et le mobile** (`api-types`, `utoipa` d'un côté,
   `serde` des deux).
   Pas maintenant : un seul jeu de types ne garantit pas la compatibilité, parce que l'app
   publiée sur les stores a toujours du retard sur le serveur. Le test de contrat reste
   nécessaire, et la crate lierait les releases des deux. À reconsidérer si les routes
   dépassent une dizaine.
3. **DTO `serde` écrits à la main, test de contrat contre `openapi.yaml`.** Retenu.

## Décision

- Un module `app::api` contient un DTO par réponse, `#[derive(Deserialize)]`, sans `Facet` :
  les DTO ne passent **jamais** la frontière FFI. Le cœur les convertit en types `domain` puis
  en `ViewModel` (qui, eux, portent `Facet`). Dans le spike, `RecipeSummary` servait aux deux :
  à séparer dès M5.
- Lecture tolérante : champs inconnus ignorés (comportement par défaut de serde, aucun
  `deny_unknown_fields`) ; champ nouveau côté app = `Option<T>` ou `#[serde(default)]`, pour
  qu'un serveur plus ancien reste lisible.
- Erreurs en `application/problem+json` : un DTO `Problem` ; la réponse devient un événement
  puis un état du `ViewModel`, jamais un texte brut affiché (plan, §7).
- **Test de contrat** (`cargo test`, sans réseau) : il lit les `examples` de chaque réponse
  dans `mobile/contracts/openapi.yaml` et les désérialise avec le DTO correspondant. Un exemple
  qui ne passe plus fait échouer la CI. Côté serveur, la CI vérifie déjà que le fichier commité
  est celui que produit `utoipa` (plan, §3.2) : les deux bouts sont tenus par le même fichier.
- Changement d'API : on ajoute, on ne casse pas. Une rupture passe par `/v2`.

## Conséquences

- Environ 100 à 150 lignes de Rust pour les quatre routes, relues comme le reste du cœur.
- Aucun outil de génération à suivre en plus de Crux, BoltFFI et Facet.
- Le schéma OpenAPI doit porter des exemples réalistes pour chaque réponse, y compris les
  erreurs : c'est une tâche de M3.
- Le §6 du plan est à corriger : DTO dans `app`, et `effects` ne contient que l'exécution
  (reqwest, rusqlite, retry, jeton).

## Mise en œuvre (M5, 2026-12-17)

- Le contrat est `contracts/openapi.yaml` à la racine (pas `mobile/contracts/`).
- `utoipa` n'y écrit pas d'exemples de réponse. Le test (`crates/app/tests/contract.rs`) les
  fabrique à partir des schémas : pour chaque réponse, un corps avec toutes les propriétés et
  un corps avec les seules propriétés requises, que les DTO doivent lire tous les deux. Le
  premier attrape un nom ou un type mal lu, le second un champ exigé par l'app que le serveur
  peut omettre. Les valeurs des énumérations (`Lang`, `unit_view`) doivent toutes être connues
  de l'app. Essayé à la main : renommer un champ d'un DTO fait échouer le test.
- DTO dans `crates/app/src/api.rs` ; ils ne lisent de la fiche que le contenu enregistré
  (`stored`, `english_recipe`) : le téléphone calcule lui-même la vue d'unités et l'échelle.
