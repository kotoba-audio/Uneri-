# Contribuer à Kotoba Uneri

Merci de ton intérêt ! Toutes les contributions sont bienvenues : code, son, design, documentation ou traductions.

## Avant de commencer

- Pour une correction simple, ouvre directement une pull request.
- Pour une fonctionnalité plus importante, ouvre d'abord une *issue* pour en discuter.
- Le document de conception [SPEC.md](SPEC.md) décrit l'architecture et la feuille de route.

## Mettre en place l'environnement

Voir [« Compiler depuis les sources »](README.md#compiler-depuis-les-sources). Avant d'envoyer une modification :

```bash
cargo test --workspace --release
cargo fmt --all
cargo clippy --workspace
```

## Règles du code audio

Le traitement du son tourne dans un thread **temps réel**. Dans `process_sample` et dans les callbacks audio :

- **aucune allocation** (pas de `Vec::push`, `Box::new`, `String`, `format!`…) : tout s'alloue dans `prepare()` ;
- **aucun verrou ni entrée/sortie** (pas de `Mutex`, de fichiers ni de logs) ;
- les réglages venant de l'interface passent par des atomiques.

Chaque nouvel effet doit être **stable** : le test `every_effect_is_stable_at_defaults_and_extremes` le vérifie automatiquement avec les réglages par défaut, minimaux et maximaux. Ajoute aussi un test de comportement si possible (voir `octaver_sub_is_one_octave_down` ou `pitch_shift_transposes`).

## Ajouter…

- **Un effet** :
  1. Crée un fichier dans `crates/or-dsp/src/fx/` et implémente le trait `Effect`.
  2. Ajoute une ligne à la macro `fx_kinds!` dans `fx/mod.rs`. Les identifiants des réglages ne doivent plus changer une fois publiés.
  3. Choisis sa famille dans `app/src/state.rs` (`category`).
- **Un style** : ajoute une entrée à `STYLES` dans `crates/or-dsp/src/styles.rs`.
- **Un artiste** : ajoute une entrée à `ARTISTS` dans `crates/or-dsp/src/artists.rs`, avec une source consultable. Photo (facultative) : licence libre uniquement, carré de 320 px dans `app/ui/artists/`, crédit dans `credits.json` et identifiant dans `photos!` (`app/src/assets.rs`).
- **Un thème** : crée un fichier CSS sur le modèle de `app/ui/vista.css` (`[data-skin="nom"]`, par-dessus `rack.css`), déclare-le dans `index.html` et `app/src/assets.rs`, puis ajoute une entrée à `SKINS` dans `app/ui/app.js`. Puis régénère les captures avec `scripts/screenshots.ps1`.

## Création originale

N'utilise que des contenus dont tu as les droits. Pas de noms, logos, visuels, presets ni réponses impulsionnelles issus de produits commerciaux.

## Licence

En contribuant, tu acceptes que ta contribution soit distribuée sous licence [GPL-3.0-or-later](LICENSE).
