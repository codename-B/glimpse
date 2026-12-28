//! Hytale `.blockymodel`: a tree of boxes and quads sharing one texture.
//!
//! The model does not name its texture. For the game's own models a table
//! generated from its item, NPC and cosmetic definitions says which one to
//! use, and which other models (eyes, clothing) attach to it. For any other
//! model the texture is looked up beside the file.
//!
//! Armour and other attachments are made of pieces that only have a place on
//! the skeleton of the player or NPC they belong to.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};

use glam::{Affine3A, Quat, Vec2, Vec3};
use serde::Deserialize;

use super::shared::texture::load_texture_from_file;
use super::{FormatLoader, LoadError, LoadResult, ModelData, TextureData, Triangle};

const UNTEXTURED: [f32; 3] = [0.75, 0.75, 0.78];

/// By model path. Every path is relative to the game's `Common` folder.
/// Regenerate with `examples/hytale_definitions.rs` after a game update.
static DEFINITIONS: LazyLock<HashMap<String, Definition>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/hytale_definitions.json")).unwrap()
});

#[derive(Deserialize)]
struct Definition {
    texture: String,
    /// Texture that recolours the grey pixels.
    gradient: Option<String>,
    attachments: Vec<Attachment>,
}

#[derive(Deserialize)]
struct Attachment {
    model: String,
    texture: String,
    gradient: Option<String>,
}

struct Part {
    data: Vec<u8>,
    texture: Option<Arc<TextureData>>,
    role: Role,
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    /// Lends its nodes without being drawn.
    Skeleton,
    Model,
    Attachment,
}

/// Layout key, top-left corner, then the texture's right and down directions.
const FACES: [(&str, Vec3, Vec3, Vec3); 6] = [
    ("front", Vec3::new(-1.0, 1.0, 1.0), Vec3::X, Vec3::NEG_Y),
    ("back", Vec3::new(1.0, 1.0, -1.0), Vec3::NEG_X, Vec3::NEG_Y),
    ("right", Vec3::new(1.0, 1.0, 1.0), Vec3::NEG_Z, Vec3::NEG_Y),
    ("left", Vec3::new(-1.0, 1.0, -1.0), Vec3::Z, Vec3::NEG_Y),
    ("top", Vec3::new(-1.0, 1.0, -1.0), Vec3::X, Vec3::Z),
    ("bottom", Vec3::new(-1.0, -1.0, 1.0), Vec3::X, Vec3::NEG_Z),
];

pub struct HytaleLoader;

impl FormatLoader for HytaleLoader {
    fn name(&self) -> &'static str {
        "Hytale"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["blockymodel"]
    }

    fn can_load(&self, data: &[u8], extension: Option<&str>) -> bool {
        match extension {
            Some(extension) => extension == "blockymodel",
            None => data
                .windows(15)
                .take(4000)
                .any(|w| w == b"\"textureLayout\""),
        }
    }

    fn load_from_bytes(&self, data: &[u8]) -> LoadResult {
        load(&[Part {
            data: data.to_vec(),
            texture: None,
            role: Role::Model,
        }])
    }

    fn load_from_path(&self, path: &Path) -> LoadResult {
        let mut model = Part {
            data: std::fs::read(path)?,
            texture: None,
            role: Role::Model,
        };
        let mut parts = Vec::new();
        let mut attachments = Vec::new();

        let common = path
            .ancestors()
            .find(|dir| dir.file_name().is_some_and(|name| name == "Common"));
        if let Some(common) = common {
            parts.extend(skeleton(path, common));
            if let Some(definition) = definition(path, common) {
                model.texture = load_texture(common, &definition.texture, &definition.gradient);
                attachments = definition
                    .attachments
                    .iter()
                    .filter_map(|a| a.load(common))
                    .collect();
            }
        }
        if model.texture.is_none() {
            model.texture = texture_beside(path).and_then(|png| load_texture_from_file(&png));
        }

        parts.push(model);
        parts.extend(attachments);
        load(&parts)
    }
}

fn load(parts: &[Part]) -> LoadResult {
    // Hytale models face +Z.
    let facing_camera = Affine3A::from_rotation_y(std::f32::consts::PI);
    let has_skeleton = parts.iter().any(|part| part.role == Role::Skeleton);
    let mut bones = HashMap::new();
    let mut triangles = Vec::new();

    for part in parts {
        let model: Model = match serde_json::from_slice(&part.data) {
            Ok(model) => model,
            Err(e) if part.role == Role::Model => {
                return Err(LoadError::InvalidData(e.to_string()))
            }
            Err(_) => continue,
        };
        let mut emit = Emit {
            role: part.role,
            snap: part.role == Role::Attachment || (part.role == Role::Model && has_skeleton),
            texture: &part.texture,
            bones: &mut bones,
            out: &mut triangles,
        };
        for node in &model.nodes {
            node.emit(facing_camera, &mut emit);
        }
    }

    if triangles.is_empty() {
        return Err(LoadError::NoGeometry);
    }
    Ok(ModelData {
        triangles,
        preview: None,
    })
}

struct Emit<'a> {
    role: Role,
    /// Whether pieces move to the node they are named after.
    snap: bool,
    texture: &'a Option<Arc<TextureData>>,
    /// Pivots of the model's nodes by name.
    bones: &'a mut HashMap<String, Affine3A>,
    out: &'a mut Vec<Triangle>,
}

#[derive(Deserialize)]
struct Model {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    name: String,
    position: Xyz,
    orientation: Xyzw,
    shape: Shape,
    #[serde(default)]
    children: Vec<Node>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shape {
    #[serde(rename = "type")]
    kind: String,
    offset: Xyz,
    stretch: Xyz,
    settings: Settings,
    #[serde(default)]
    texture_layout: HashMap<String, FaceLayout>,
    visible: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    #[serde(default)]
    is_piece: bool,
    size: Option<Xyz>,
    normal: Option<String>,
}

/// `z` is absent from quad sizes and texture offsets.
#[derive(Deserialize)]
struct Xyz {
    x: f32,
    y: f32,
    #[serde(default)]
    z: f32,
}

impl Xyz {
    fn vec(&self) -> Vec3 {
        Vec3::new(self.x, self.y, self.z)
    }
}

#[derive(Deserialize)]
struct Xyzw {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

#[derive(Deserialize)]
struct FaceLayout {
    offset: Xyz,
    mirror: Mirror,
    angle: f32,
}

#[derive(Deserialize)]
struct Mirror {
    x: bool,
    y: bool,
}

impl Node {
    fn emit(&self, parent: Affine3A, emit: &mut Emit) {
        let shape = &self.shape;
        let Xyzw { x, y, z, w } = self.orientation;
        let own = || {
            parent
                * Affine3A::from_rotation_translation(
                    Quat::from_xyzw(x, y, z, w).normalize(),
                    self.position.vec(),
                )
        };
        let bone = (emit.snap && shape.settings.is_piece)
            .then(|| emit.bones.get(&self.name).copied())
            .flatten();
        let pivot = bone.unwrap_or_else(own);
        if emit.role != Role::Attachment {
            emit.bones.entry(self.name.clone()).or_insert(pivot);
        }

        let drawn = shape.visible && emit.role != Role::Skeleton;
        if let (true, Some(size)) = (drawn, &shape.settings.size) {
            let to_model = pivot
                * Affine3A::from_scale_rotation_translation(
                    shape.stretch.vec(),
                    Quat::IDENTITY,
                    shape.offset.vec(),
                );
            if shape.kind == "quad" {
                // A quad is one face of a flat box.
                let (face, size) = match shape.settings.normal.as_deref() {
                    Some("-Z") => (1, Vec3::new(size.x, size.y, 0.0)),
                    Some("+X") => (2, Vec3::new(0.0, size.y, size.x)),
                    Some("-X") => (3, Vec3::new(0.0, size.y, size.x)),
                    Some("+Y") => (4, Vec3::new(size.x, 0.0, size.y)),
                    Some("-Y") => (5, Vec3::new(size.x, 0.0, size.y)),
                    _ => (0, Vec3::new(size.x, size.y, 0.0)),
                };
                let layout = &shape.texture_layout;
                if let Some(layout) = layout.get("front").or(layout.values().next()) {
                    emit_face(face, size, layout, to_model, emit.texture, emit.out);
                }
            } else {
                let size = size.vec();
                for (face, (name, ..)) in FACES.iter().enumerate() {
                    if let Some(layout) = shape.texture_layout.get(*name) {
                        emit_face(face, size, layout, to_model, emit.texture, emit.out);
                    }
                }
            }
        }

        // Children hang off the shape's centre.
        let child = pivot * Affine3A::from_translation(shape.offset.vec());
        for node in &self.children {
            node.emit(child, emit);
        }
    }
}

fn emit_face(
    face: usize,
    size: Vec3,
    layout: &FaceLayout,
    to_model: Affine3A,
    texture: &Option<Arc<TextureData>>,
    out: &mut Vec<Triangle>,
) {
    let (_, corner, right, down) = FACES[face];
    let texture_size = texture
        .as_ref()
        .map_or(Vec2::ONE, |t| Vec2::new(t.width as f32, t.height as f32));

    // The angle turns the texture about the layout offset.
    let (sin, cos) = layout.angle.to_radians().sin_cos();
    let flip = |mirrored: bool| if mirrored { -1.0 } else { 1.0 };
    let u = Vec2::new(cos, sin) * right.abs().dot(size) * flip(layout.mirror.x);
    let v = Vec2::new(-sin, cos) * down.abs().dot(size) * flip(layout.mirror.y);

    let vertex = |s: f32, t: f32| {
        let position =
            to_model.transform_point3(size / 2.0 * (corner + 2.0 * (s * right + t * down)));
        let uv = (layout.offset.vec().truncate() + s * u + t * v) / texture_size;
        (position.to_array(), uv.to_array())
    };
    let quad = [
        vertex(0.0, 0.0),
        vertex(1.0, 0.0),
        vertex(1.0, 1.0),
        vertex(0.0, 1.0),
    ];
    for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
        out.push(Triangle {
            verts: [quad[a].0, quad[b].0, quad[c].0],
            uvs: [quad[a].1, quad[b].1, quad[c].1],
            color: if texture.is_some() {
                [1.0; 3]
            } else {
                UNTEXTURED
            },
            texture: texture.clone(),
        });
    }
}

fn definition(model: &Path, common: &Path) -> Option<&'static Definition> {
    let key = model
        .strip_prefix(common)
        .ok()?
        .to_str()?
        .replace('\\', "/");
    DEFINITIONS.get(&key)
}

/// Things worn by the player.
const WORN: [&str; 3] = ["Items/Armors", "Cosmetics", "Characters"];

/// The NPC or player that an attachment's pieces are placed on.
fn skeleton(model: &Path, common: &Path) -> Option<Part> {
    let relative = model.strip_prefix(common).ok()?;
    let skeleton = if relative.iter().any(|dir| dir == "Attachments") {
        model
            .ancestors()
            .map(|dir| dir.join("Model.blockymodel"))
            .find(|npc| npc.exists())?
    } else if WORN.iter().any(|dir| relative.starts_with(dir)) {
        common.join("Characters/Player.blockymodel")
    } else {
        return None;
    };
    if skeleton == model {
        return None;
    }
    Some(Part {
        data: std::fs::read(skeleton).ok()?,
        texture: None,
        role: Role::Skeleton,
    })
}

impl Attachment {
    fn load(&self, common: &Path) -> Option<Part> {
        Some(Part {
            data: std::fs::read(common.join(&self.model)).ok()?,
            texture: load_texture(common, &self.texture, &self.gradient),
            role: Role::Attachment,
        })
    }
}

fn load_texture(
    common: &Path,
    texture: &str,
    gradient: &Option<String>,
) -> Option<Arc<TextureData>> {
    let mut texture = load_texture_from_file(&common.join(texture))?;
    let gradient = gradient
        .as_ref()
        .and_then(|png| load_texture_from_file(&common.join(png)));
    if let Some(gradient) = gradient {
        // A grey pixel is an index into the gradient.
        for pixel in Arc::make_mut(&mut texture).data.as_chunks_mut::<4>().0 {
            if pixel[0] == pixel[1] && pixel[1] == pixel[2] {
                let at = pixel[0] as usize * gradient.width as usize / 256 * 4;
                pixel[..3].copy_from_slice(&gradient.data[at..at + 3]);
            }
        }
    }
    Some(texture)
}

fn texture_beside(model: &Path) -> Option<PathBuf> {
    let dir = model.parent()?;
    let stem = model.file_stem()?.to_str()?;
    let here = pngs(dir);
    let named = |prefix: &str| {
        here.iter().find(|png| {
            file_name(png)
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with(['.', '_']))
        })
    };

    named(&format!("{stem}_Texture"))
        .or_else(|| named(stem))
        .cloned()
        .or_else(|| {
            ["_Textures", "_Texture", ""].iter().find_map(|suffix| {
                pngs(&dir.join(format!("{stem}{suffix}")))
                    .into_iter()
                    .next()
            })
        })
        .or_else(|| named("Texture").cloned())
        // Variants often share a texture.
        .or_else(|| {
            stem.rmatch_indices('_')
                .find_map(|(end, _)| named(&stem[..end]).cloned())
        })
        .or_else(|| (here.len() == 1).then(|| here[0].clone()))
}

fn pngs(dir: &Path) -> Vec<PathBuf> {
    let mut pngs = sorted_entries(dir);
    pngs.retain(|path| {
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    });
    pngs
}

fn sorted_entries(dir: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    entries
}

fn file_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
}
