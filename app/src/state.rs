//! Conversions JSON (pour l'interface web) et sauvegarde de l'état sur disque.

use std::path::PathBuf;

use or_dsp::artists::ARTISTS;
use or_dsp::chain::ChainSettings;
use or_dsp::fx::FxKind;
use or_dsp::oversampling::Factor;
use or_dsp::styles::STYLES;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Auteur, licence et page d'origine de chaque photo d'artiste (images : app/ui/artists/).
const PHOTO_CREDITS: &str = include_str!("../ui/artists/credits.json");

/// Famille d'un effet (onglets du pedalboard).
pub fn category(kind: FxKind) -> &'static str {
    use FxKind::*;
    match kind {
        Gate | Compressor | Swell => "dynamics",
        Boost | Drive | Thrash | Bitcrusher | Amp | GuitarAmp => "drive",
        EnvFilter | Wah | Eq | Cab => "filter",
        Octaver | Pitch | Detune => "pitch",
        Chorus | Flanger | Phaser | Tremolo | Vibrato | Rotary | RingMod => "modulation",
        Delay | Reverb => "space",
    }
}

/// Le catalogue complet : effets, réglages, styles. L'interface est générée à partir
/// de ces données, rien n'est dupliqué côté JavaScript.
pub fn catalog() -> Value {
    let fx: Vec<Value> = FxKind::ALL
        .iter()
        .map(|&k| {
            let params: Vec<Value> = k
                .params()
                .iter()
                .map(|p| {
                    json!({
                        "id": p.id, "name": p.name, "min": p.min, "max": p.max, "default": p.default,
                        "unit": p.unit, "log": p.log, "choices": p.choices,
                    })
                })
                .collect();
            json!({
                "id": k.id(), "name": k.name(), "description": k.description(),
                "category": category(k), "params": params,
            })
        })
        .collect();
    let styles: Vec<Value> = STYLES
        .iter()
        .map(|s| {
            json!({
                "id": s.id, "instrument": s.instrument.id(), "name": s.name, "description": s.description,
                "color": format!("#{:02x}{:02x}{:02x}", s.color[0], s.color[1], s.color[2]),
                "settings": settings_to_json(&s.settings()),
            })
        })
        .collect();
    let photos: Value = serde_json::from_str(PHOTO_CREDITS).expect("credits.json valide");
    let artists: Vec<Value> = ARTISTS
        .iter()
        .map(|a| {
            json!({
                "id": a.id, "instrument": a.instrument.id(), "name": a.name, "genre": a.genre,
                "description": a.sound, "recipe": a.recipe, "source": a.source,
                "photo": photos.get(a.id), "settings": settings_to_json(&a.settings()),
            })
        })
        .collect();
    json!({ "fx": fx, "styles": styles, "artists": artists })
}

pub fn settings_to_json(s: &ChainSettings) -> Value {
    let mut fx = Map::new();
    for (k, state) in FxKind::ALL.iter().zip(&s.fx) {
        let params: Map<String, Value> =
            k.params().iter().zip(&state.params).map(|(spec, v)| (spec.id.to_string(), json!(v))).collect();
        fx.insert(k.id().to_string(), json!({ "enabled": state.enabled, "params": params }));
    }
    json!({
        "input_gain_db": s.input_gain_db,
        "output_gain_db": s.output_gain_db,
        "oversampling": s.oversampling as u8,
        "fx": fx,
    })
}

/// Reconstruit des réglages à partir du JSON (les champs inconnus ou absents gardent
/// leur valeur par défaut : les vieux fichiers restent lisibles).
pub fn settings_from_json(v: &Value) -> ChainSettings {
    let mut s = ChainSettings::default();
    let num = |v: &Value| v.as_f64().map(|x| x as f32);
    if let Some(x) = v.get("input_gain_db").and_then(num) {
        s.input_gain_db = x;
    }
    if let Some(x) = v.get("output_gain_db").and_then(num) {
        s.output_gain_db = x;
    }
    if let Some(x) = v.get("oversampling").and_then(Value::as_u64) {
        s.oversampling = factor(x as u32);
    }
    if let Some(fx) = v.get("fx").and_then(Value::as_object) {
        for kind in FxKind::ALL {
            let Some(entry) = fx.get(kind.id()) else { continue };
            if let Some(e) = entry.get("enabled").and_then(Value::as_bool) {
                s.fx_mut(kind).enabled = e;
            }
            if let Some(params) = entry.get("params").and_then(Value::as_object) {
                for (id, value) in params {
                    if let (Some(x), Some(_)) = (num(value), kind.param_index(id)) {
                        s.set(kind, id, x);
                    }
                }
            }
        }
    }
    s
}

pub fn factor(n: u32) -> Factor {
    match n {
        1 => Factor::X1,
        2 => Factor::X2,
        _ => Factor::X4,
    }
}

/// Ce qui est sauvegardé entre deux lancements.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Persisted {
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub input_channel: usize,
    pub sample_rate: u32,
    pub buffer_size: Option<u32>,
    pub autostart: bool,
    pub style: Option<String>,
    pub settings: Option<Value>,
    pub metro_bpm: f32,
    pub metro_volume: f32,
    /// Skin de l'interface (identifiant CSS).
    pub skin: String,
    /// Instrument joué : « bass » ou « guitar ».
    pub instrument: String,
}

impl Default for Persisted {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            input_channel: 0,
            sample_rate: 48_000,
            buffer_size: None,
            autostart: false,
            style: Some(STYLES[0].id.to_string()),
            settings: None,
            metro_bpm: 100.0,
            metro_volume: 0.4,
            skin: "rack".into(),
            instrument: "bass".into(),
        }
    }
}

fn config_path() -> Option<PathBuf> {
    // Dossier de configuration alternatif (tests, captures d'écran…).
    if let Some(dir) = std::env::var_os("KOTOBA_UNERI_CONFIG_DIR") {
        return Some(PathBuf::from(dir).join("state.json"));
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("Kotoba Audio").join("Uneri").join("state.json"))
}

/// Dossier des données locales non sauvegardées (cache de la WebView…) :
/// `%LOCALAPPDATA%\Kotoba Audio\Uneri` sous Windows.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("KOTOBA_UNERI_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .map(|base| base.join("Kotoba Audio").join("Uneri"))
}

impl Persisted {
    pub fn load() -> Self {
        let Some(txt) = config_path().and_then(|p| std::fs::read_to_string(p).ok()) else {
            return Self::default();
        };
        // Un éditeur Windows peut ajouter un BOM UTF-8 en tête : on l'ignore.
        match serde_json::from_str(txt.trim_start_matches('\u{feff}')) {
            Ok(saved) => saved,
            Err(e) => {
                eprintln!("état sauvegardé illisible ({e}) : valeurs par défaut");
                Self::default()
            }
        }
    }

    pub fn save(&self) {
        let Some(path) = config_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(txt) = serde_json::to_string_pretty(self) {
            if let Err(e) = std::fs::write(&path, txt) {
                eprintln!("sauvegarde impossible ({}) : {e}", path.display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_branded() {
        assert_eq!(Persisted::default().skin, "rack");
    }

    #[test]
    fn settings_roundtrip() {
        for style in STYLES {
            let s = style.settings();
            assert_eq!(settings_from_json(&settings_to_json(&s)), s, "{}", style.id);
        }
    }

    /// La page « Effets » du site lit ce fichier. Pour le mettre à jour :
    /// `KOTOBA_UNERI_UPDATE_SITE=1 cargo test -p kotoba-uneri-app site_effects`
    #[test]
    fn site_effects_up_to_date() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/site/effets.json");
        let fx: Vec<Value> = FxKind::ALL
            .iter()
            .map(|&k| {
                let params: Vec<_> =
                    k.params().iter().map(|p| json!({ "name": p.name, "choices": p.choices })).collect();
                json!({
                    "id": k.id(), "name": k.name(), "description": k.description(),
                    "category": category(k), "params": params,
                })
            })
            .collect();
        let expected = Value::from(fx);
        if std::env::var_os("KOTOBA_UNERI_UPDATE_SITE").is_some() {
            std::fs::write(path, serde_json::to_string_pretty(&expected).unwrap() + "\n").unwrap();
        }
        let current: Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap_or_default()).unwrap_or_default();
        assert_eq!(current, expected, "docs/site/effets.json n'est plus à jour (voir le commentaire du test)");
    }
}
