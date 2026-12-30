<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/kotoba-audio-dark.png">
    <img src="docs/images/kotoba-audio.png" alt="Kotoba Audio" width="220">
  </picture>
</p>

<h1 align="center">Kotoba Uneri <sub>うねり</sub></h1>

<p align="center">
  <b>Amplis basse et guitare et pedalboard complet. Libre et gratuit.</b><br>
  Application autonome et plugin VST3 / CLAP, pour Windows et macOS.
</p>

<p align="center">
  <a href="https://github.com/kotoba-audio/Uneri-/releases/latest"><b>Télécharger</b></a> ·
  <a href="#premier-lancement">Premier lancement</a> ·
  <a href="#ce-quil-y-a-dedans">Fonctionnalités</a> ·
  <a href="#compiler-depuis-les-sources">Compiler</a> ·
  <a href="CONTRIBUTING.md">Contribuer</a>
</p>

<p align="center">
  <a href="https://github.com/kotoba-audio/Uneri-/actions/workflows/ci.yml"><img src="https://github.com/kotoba-audio/Uneri-/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/kotoba-audio/Uneri-/releases/latest"><img src="https://img.shields.io/github/v/release/kotoba-audio/Uneri-?include_prereleases&label=version" alt="Dernière version"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-blue" alt="Licence GPL-3.0"></a>
</p>

<p align="center">
  <img src="docs/images/skin-rack.png" alt="Kotoba Uneri : accordeur, métronome, roue des styles et ampli Arashi" width="100%">
</p>

Branche ton instrument sur ta carte son et joue, ou charge le plugin dans ton logiciel de MAO. Le son est écrit en **Rust**, l'interface est une page web affichée par une WebView native.

> *Kotoba Uneri is a free and open source bass and guitar amp simulator and pedalboard, as a standalone app and a VST3/CLAP plugin. The UI and docs are in French for now; contributions in English are welcome.*

## Télécharger

Tout est dans les **[Releases](https://github.com/kotoba-audio/Uneri-/releases/latest)**.

| Fichier | Pour qui |
|---|---|
| `KotobaUneri-x.y.z.exe` | **Windows**, l'application seule : rien à installer |
| `KotobaUneri-x.y.z-windows-x64.zip` | **Windows**, l'application et les plugins |
| `KotobaUneri-x.y.z-macos-universal.dmg` | **macOS 11+** (Apple Silicon et Intel), l'application |
| `KotobaUneri-x.y.z-macos-universal.zip` | **macOS 11+**, l'application et les plugins |
| `SHA256SUMS*.txt` | Sommes de contrôle |

Sous Windows, il faut le runtime **Microsoft WebView2**, déjà présent sur Windows 10 et 11 à jour. L'application macOS n'est pas signée par Apple : au premier lancement, va dans Réglages Système > Confidentialité et sécurité, puis « Ouvrir quand même ».

## Premier lancement

1. Ouvre les **Options** (⚙) et choisis l'entrée de ta carte son, puis le canal où l'instrument est branché.
2. Choisis la sortie. Le casque est conseillé, pour éviter le larsen.
3. Clique sur le bouton marche, en haut à droite.

**Plugins** : copie les fichiers puis relance la détection dans ton logiciel.

| | VST3 | CLAP |
|---|---|---|
| Windows | `C:\Program Files\Common Files\VST3\` | `C:\Program Files\Common Files\CLAP\` |
| macOS | `~/Library/Audio/Plug-Ins/VST3/` | `~/Library/Audio/Plug-Ins/CLAP/` |

Le plugin utilise l'interface générique de ton logiciel de MAO.

## Ce qu'il y a dedans

- **Shinkai** (深海), l'ampli basse : préampli à lampe simulé, *blend* clair/saturé, égaliseur 3 bandes, baffles 4x10, 8x10 et 1x15.
- **Arashi** (嵐), l'ampli guitare : canaux Clean, Crunch et Lead, graves, médiums, aigus, présence, baffles 4x12, 2x12 et 1x12.
- **22 effets** et une simulation de baffle.
- **25 styles prêts à jouer** : tu choisis, toute la chaîne se règle, tu retouches ensuite.
- **58 presets d'artistes** (53 guitaristes, 5 bassistes), de Mac DeMarco à James Hetfield : photo, « comment ça sonne », « comment c'est fait » et source.
- **Limiteur de sortie** : le son reste sous -1 dBFS, sans écrêtage. Un voyant CLIP signale une entrée trop forte.
- **Accordeur** jusqu'au Si grave des 5 cordes, **métronome** avec tap tempo.
- **Visualiseur** : après une minute d'inactivité, ou avec la touche **V**.
- Réglages sauvegardés automatiquement, plus de 110 paramètres automatisables dans le plugin.
- Léger : tout allumé, environ 6 % d'un cœur de processeur à 48 kHz.

### Les effets

| Famille | Effets |
|---|---|
| Dynamique | Noise Gate · Compresseur · Swell |
| Saturation | Boost · Drive (crunch, overdrive, fuzz) · Thrash · Bitcrusher |
| Filtres | Auto-Wah · Wah · EQ 5 bandes · Baffle |
| Hauteur | Octaver · Pitch Shift (±2 octaves) · Detune |
| Modulation | Ring Mod · Chorus · Flanger · Phaser · Vibrato · Rotary · Trémolo |
| Espace | Delay · Reverb |

Pensés pour la basse : le chorus et la reverb laissent les graves intacts, le drive et le Thrash ont un *blend* qui garde la fondamentale propre.

### Les styles

- **Basse** : Clean, Funk Slap, Motown, Rock, Punk, Metal, Thrash Metal, Djent, Reggae / Dub, Synth Bass, Fuzz Doom, Jazz, Ambient.
- **Guitare** : Clean, Blues, Funk, Classic Rock, Hard Rock, Grunge, Metal, Thrash Metal, Djent, Shoegaze, Surf, Jazz.

### Les artistes

Ces presets s'inspirent du son des artistes, sans affiliation ni approbation de leur part. Ce sont des points de départ réglés d'après des interviews et des articles, pas des copies. Les photos sont sous licence libre : auteur et licence sont affichés sur chaque fiche et listés dans [`credits.json`](app/ui/artists/credits.json). Ils sont dans l'application, pas dans le plugin.

## Thèmes

Deux thèmes, au choix dans **Options > Apparence** : **Uneri**, un rack photoréaliste dont la lumière suit le preset, et **Vista**, tout en verre Aero.

<p align="center">
  <img src="docs/images/skins.png" alt="Les thèmes Uneri et Vista" width="100%">
</p>

## Comment ça marche

```mermaid
flowchart LR
    IN([Basse ou guitare]) --> ENGINE
    subgraph ENGINE [Moteur audio Rust]
        direction LR
        G[Gate] --> C[Compresseur] --> FX[Hauteur, filtres, saturation] --> AMP[Shinkai ou Arashi] --> CAB[Baffle] --> MOD[Modulation, delay, reverb] --> LIM[Limiteur]
    end
    ENGINE --> OUT([Casque ou enceintes])
    UI[Interface web] <-- JSON --> ENGINE
```

| Dossier | Rôle |
|---|---|
| [`crates/or-dsp`](crates/or-dsp) | Tout le son : effets, amplis, chaîne, limiteur, styles, artistes, accordeur. Sans dépendance. |
| [`plugin`](plugin) | Plugin VST3 / CLAP, avec [nih-plug](https://github.com/robbert-vdh/nih-plug). |
| [`app`](app) | Application autonome : audio temps réel ([cpal](https://github.com/RustAudio/cpal)) et pont vers l'interface ([wry](https://github.com/tauri-apps/wry)). |
| [`app/ui`](app/ui) | Interface en HTML, CSS et JavaScript, sans framework ni étape de build. |
| [`SPEC.md`](SPEC.md) | Conception et feuille de route. |

Ajouter un effet : écris une structure qui implémente `Effect`, puis ajoute-la à `fx_kinds!`. La pédale, le paramètre du plugin et la sauvegarde sont générés. Détails dans [CONTRIBUTING.md](CONTRIBUTING.md).

## Compiler depuis les sources

**Windows** : [Rust](https://rustup.rs) et les Visual Studio Build Tools (« Développement Desktop en C++ »).

**macOS** : [Rust](https://rustup.rs), `xcode-select --install`, `pipx install dmgbuild==1.6.5` et `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.

```bash
cargo test --workspace                      # tests
cargo run -p kotoba-uneri-app --release     # application
cargo xtask bundle kotoba-uneri --release   # plugins, dans target/bundled/
powershell -File scripts/package.ps1        # paquet Windows, dans dist/
bash scripts/package-macos.sh               # paquet macOS, dans dist/
```

<details>
<summary>Travailler sur l'interface</summary>

- Dans l'application, avec rechargement par F5 (PowerShell) : `$env:KOTOBA_UNERI_UI_DIR="app/ui"; cargo run -p kotoba-uneri-app`
- Dans un navigateur : `target\release\kotoba-uneri.exe --dump-ui-mock app/ui/dev-mock.js`, puis ouvre `app/ui/index.html?skin=rack&demo=1`.
- Régénérer les images : `powershell -File scripts/screenshots.ps1`

</details>

## Licence

Kotoba Uneri est un logiciel de **Kotoba Audio**, distribué sous licence [GPL-3.0-or-later](LICENSE).
