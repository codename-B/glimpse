//! Regenerates `assets/hytale_definitions.json` from an extracted Hytale
//! `Assets.zip`:
//!
//! ```text
//! cargo run --example hytale_definitions -- <assets folder>
//! ```

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

/// Asset folders whose JSON pairs models with textures.
const DEFINITION_DIRS: [&str; 3] = [
    "Server/Item/Items",
    "Server/Models",
    "Cosmetics/CharacterCreator",
];

const OUTPUT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/hytale_definitions.json"
);

struct Definition {
    skin: Skin,
    attachments: Vec<(String, Skin)>,
    /// Lower wins when several definitions share a model.
    rank: usize,
}

#[derive(Clone)]
struct Skin {
    texture: String,
    /// Set and id.
    gradient: Option<(String, String)>,
}

fn main() {
    let assets = PathBuf::from(std::env::args().nth(1).expect("assets folder"));

    let mut models = BTreeMap::new();
    for dir in DEFINITION_DIRS {
        read_definitions(&assets.join(dir), &mut models);
    }
    let gradients = read_gradients(&assets);
    let skin = |skin: &Skin| {
        let gradient = skin.gradient.as_ref().and_then(|g| gradients.get(g));
        (skin.texture.clone(), gradient.cloned())
    };

    let lines: Vec<String> = models
        .iter()
        .map(|(model, definition)| {
            let (texture, gradient) = skin(&definition.skin);
            let attachments: Vec<Value> = definition
                .attachments
                .iter()
                .map(|(model, attachment)| {
                    let (texture, gradient) = skin(attachment);
                    json!([model, texture, gradient])
                })
                .collect();
            format!(
                "{}: {}",
                json!(model),
                json!([texture, gradient, attachments])
            )
        })
        .collect();
    std::fs::write(OUTPUT, format!("{{\n{}\n}}\n", lines.join(",\n"))).unwrap();
    println!("{} models", lines.len());
}

/// Gradient texture by set and id.
fn read_gradients(assets: &Path) -> HashMap<(String, String), String> {
    let path = assets.join("Cosmetics/CharacterCreator/GradientSets.json");
    let sets: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();

    let mut gradients = HashMap::new();
    for set in sets.as_array().unwrap() {
        for (id, gradient) in set["Gradients"].as_object().unwrap() {
            if let (Some(set), Some(texture)) = (set["Id"].as_str(), gradient["Texture"].as_str()) {
                gradients.insert((set.to_owned(), id.clone()), texture.to_owned());
            }
        }
    }
    gradients
}

fn read_definitions(dir: &Path, out: &mut BTreeMap<String, Definition>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    entries.sort();

    for path in entries {
        if path.extension().is_none_or(|e| e != "json") {
            read_definitions(&path, out);
        } else if let Some(value) = std::fs::read_to_string(&path)
            .ok()
            .filter(|json| json.contains(".blockymodel"))
            .and_then(|json| serde_json::from_str(&json).ok())
        {
            // The base variant tends to have the shortest name.
            let rank = path.file_name().unwrap().len();
            collect_definitions(&value, None, rank, out);
        }
    }
}

/// A block state names a model and inherits the block's texture.
fn collect_definitions(
    value: &Value,
    inherited: Option<&str>,
    rank: usize,
    out: &mut BTreeMap<String, Definition>,
) {
    match value {
        Value::Object(object) => {
            let texture = own_texture(object).or(inherited);
            for key in ["Model", "CustomModel"] {
                let (Some(model), Some(texture)) =
                    (object.get(key).and_then(Value::as_str), texture)
                else {
                    continue;
                };
                if model.ends_with(".blockymodel")
                    && out.get(model).is_none_or(|known| rank < known.rank)
                {
                    let attachments = object
                        .get("DefaultAttachments")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|attachment| {
                            let attachment = attachment.as_object()?;
                            let model = attachment.get("Model")?.as_str()?;
                            Some((model.to_owned(), skin(attachment, own_texture(attachment)?)))
                        })
                        .collect();
                    let definition = Definition {
                        skin: skin(object, texture),
                        attachments,
                        rank,
                    };
                    out.insert(model.to_owned(), definition);
                }
            }
            for value in object.values() {
                collect_definitions(value, texture, rank, out);
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_definitions(value, inherited, rank, out);
            }
        }
        _ => {}
    }
}

fn skin(object: &Map<String, Value>, texture: &str) -> Skin {
    let name = |key| Some(object.get(key)?.as_str()?.to_owned());
    Skin {
        texture: texture.to_owned(),
        gradient: name("GradientSet").zip(name("GradientId")),
    }
}

fn own_texture(object: &Map<String, Value>) -> Option<&str> {
    direct_texture(object).or_else(|| {
        // e.g. `CustomModelTexture` or `Textures`
        object
            .iter()
            .filter(|(key, _)| key.contains("Texture"))
            .find_map(|(_, value)| nested_texture(value))
    })
}

fn direct_texture(object: &Map<String, Value>) -> Option<&str> {
    ["Texture", "GreyscaleTexture"]
        .iter()
        .find_map(|key| object.get(*key)?.as_str())
}

fn nested_texture(value: &Value) -> Option<&str> {
    match value {
        Value::Object(object) => {
            direct_texture(object).or_else(|| object.values().find_map(nested_texture))
        }
        Value::Array(values) => values.iter().find_map(nested_texture),
        _ => None,
    }
}
