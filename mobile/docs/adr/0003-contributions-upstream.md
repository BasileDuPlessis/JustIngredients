# ADR 3 — Dépendances jeunes : corriger chez le projet d'origine, sans bloquer le produit

- Statut : accepté
- Date : 2026-12-15
- Concerne : Crux (crux_core, crux_http), BoltFFI, Facet, et toute dépendance 0.x de `mobile/`

## Contexte

L'app mobile s'appuie sur des outils jeunes, en 0.x, qui changent souvent (plan, §4 et §11).
Leurs défauts nous concernent directement. On ne les traite pas comme des boîtes noires, mais
le planning (7 à 8 semaines) ne peut pas attendre qu'une PR soit fusionnée puis publiée.

## Décision

**Contournement local et correction chez le projet d'origine, en parallèle.** Pas l'un ou l'autre.

### Démarche, dans cet ordre

1. **Chercher l'existant** : issues, PR et commits du projet (y compris non publiés).
   Si le problème est connu, on s'abonne et on ajoute au besoin une reproduction ;
   on ne le redécouvre pas.
2. **Analyser le code source** de la dépendance et isoler la cause.
   **Limite de temps : environ une demi-journée.** Au-delà : contournement et issue
   détaillée, sans PR.
3. **Contourner localement**, au plus petit endroit possible, avec un commentaire qui
   renvoie à l'issue ou à la PR. Le produit continue d'avancer.
4. **Reproduction minimale**, indépendante du produit (aucun type, nom ni donnée de
   JustIngredients).
5. **Test de non-régression** écrit avant la correction, qui échoue sans elle.
6. **Correction** dans un fork, sur une branche dédiée, en suivant les conventions
   du projet (formatage, lint, message de commit, changelog).
7. **Validation** : tests du projet, puis builds réels de l'app (iOS et Android) avec la
   dépendance corrigée.
8. **Publication** (issue, PR, commentaire) : **seulement après accord explicite du
   propriétaire**, sur le texte exact.
9. **Retour à la version officielle** dès qu'elle contient la correction, et suppression
   du contournement.

### Forks : traçables et temporaires

- Un fork se branche uniquement par `[patch.crates-io]` sur un **git rev précis**, jamais
  sur une branche mobile.
- Chaque patch figure dans `mobile/docs/patches.md` : dépendance, version, raison, lien
  vers l'issue ou la PR, condition de retrait, date de revue.
- Un patch sans PR ouverte, ou ouvert depuis plus de 3 mois, doit être justifié à nouveau
  ou retiré.

### Exception à la règle des versions (§4 du plan)

La règle « stable depuis au moins un mois » ne s'applique pas à une version qui contient
notre propre correctif : on peut la prendre dès sa sortie, après les tests de l'étape 7.

### Interdits

- Modifier à la main les bindings ou les types générés (Swift, Kotlin) pour masquer un
  défaut du générateur. On corrige le générateur, ou on contourne côté Rust.
- Envoyer dans une contribution du code propriétaire, des données privées, des secrets,
  des URL internes ou des journaux du produit.
- Publier quoi que ce soit sans l'accord du propriétaire (étape 8).

### Avant la première contribution

- Vérifier si le projet demande un CLA ou une signature DCO (Crux est sous licence
  Apache-2.0).
- Le propriétaire vérifie que son contrat de travail permet de contribuer à l'open source
  sous son nom.

## Conséquences

- Le produit n'attend jamais le projet d'origine.
- Chaque écart à une version officielle est visible, justifié et daté.
- Coût : environ une demi-journée par défaut non trivial, plus le temps de revue chez le
  projet d'origine.

## Premier cas, trouvé pendant M0

`crux_http` 0.20.0, `Http::get(url)` (et les autres méthodes), dans `lib.rs` :
`url.as_ref().parse().unwrap()`. Une URL invalide fait paniquer le cœur.

- Contournement en place : `mobile/spike/shared/src/app.rs` (tag `spike-m0`) valide l'URL avec
  `Url::parse` avant d'appeler `Http::get`.
  Test : `bad_base_url_goes_offline_without_panicking`.
- Issue publiée le 2026-12-15 : https://github.com/redbadger/crux/issues/730 (texte validé
  par le propriétaire). Correction prête en local, sans changement d'API ; la PR attend que
  les mainteneurs acceptent l'issue (`CONTRIBUTING.md` de Crux).
- Pas de CLA ni de DCO chez Crux ; contributions sous le compte `BasileDuPlessis`, validées par
  le propriétaire.
