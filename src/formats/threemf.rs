//! If the 3MF package has a readable thumbnail, the default loader stops there.
//! Otherwise it loads the meshes and components, including colors from base
//! materials and color groups.
//!
//! Bambu and Orca can store a mesh in a separate `.model` file. In that case
//! the component's `p:path` tells us which file to open.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;
use std::rc::Rc;
use std::str::FromStr;

use glam::{Affine3A, Vec3};
use image::RgbaImage;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use zip::ZipArchive;

use super::shared::z_up_to_y_up;
use super::{FormatLoader, LoadError, LoadResult, ModelData, Triangle};

const ROOT_MODEL: &str = "3D/3dmodel.model";
const MAX_DEPTH: u32 = 16;

type Color = [f32; 3];

pub struct ThreeMfLoader;

impl FormatLoader for ThreeMfLoader {
    fn name(&self) -> &'static str {
        "3MF"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["3mf"]
    }

    fn can_load(&self, data: &[u8], extension: Option<&str>) -> bool {
        extension == Some("3mf") || data.starts_with(b"PK\x03\x04")
    }

    fn load_from_bytes(&self, data: &[u8]) -> LoadResult {
        load(data, true)
    }

    fn load_mesh_from_path(&self, path: &Path) -> LoadResult {
        load(&std::fs::read(path)?, false)
    }
}

fn load(data: &[u8], use_preview: bool) -> LoadResult {
    let mut package = Package {
        archive: ZipArchive::new(Cursor::new(data)).map_err(invalid)?,
        parts: HashMap::new(),
    };
    if let Some(preview) = use_preview.then(|| package.preview()).flatten() {
        return Ok(ModelData {
            triangles: Vec::new(),
            preview: Some(preview),
        });
    }
    let root = package.part(ROOT_MODEL)?;

    let mut triangles = Vec::new();
    for item in &root.items {
        package.emit(ROOT_MODEL, item, Affine3A::IDENTITY, 0, &mut triangles)?;
    }

    if triangles.is_empty() {
        return Err(LoadError::NoGeometry);
    }
    Ok(ModelData {
        triangles,
        preview: None,
    })
}

/// A build item or component.
struct Reference {
    path: Option<String>,
    object: u32,
    transform: Affine3A,
}

#[derive(Default)]
struct Object {
    color: Option<Color>,
    vertices: Vec<Vec3>,
    triangles: Vec<([usize; 3], Option<Color>)>,
    components: Vec<Reference>,
}

/// One `.model` file.
#[derive(Default)]
struct Part {
    objects: HashMap<u32, Object>,
    items: Vec<Reference>,
}

struct Package<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    parts: HashMap<String, Rc<Part>>,
}

impl Package<'_> {
    /// The package thumbnail, if present.
    fn preview(&mut self) -> Option<RgbaImage> {
        let target = thumbnail_target(self.archive.by_name("_rels/.rels").ok()?)?;
        let mut bytes = Vec::new();
        self.archive
            .by_name(target.trim_start_matches('/'))
            .ok()?
            .read_to_end(&mut bytes)
            .ok()?;
        Some(image::load_from_memory(&bytes).ok()?.into_rgba8())
    }

    fn part(&mut self, path: &str) -> Result<Rc<Part>, LoadError> {
        if let Some(part) = self.parts.get(path) {
            return Ok(part.clone());
        }
        let part = Rc::new(parse_part(self.archive.by_name(path).map_err(invalid)?)?);
        self.parts.insert(path.to_string(), part.clone());
        Ok(part)
    }

    /// Appends the referenced object's triangles in world space.
    fn emit(
        &mut self,
        current_path: &str,
        reference: &Reference,
        parent: Affine3A,
        depth: u32,
        out: &mut Vec<Triangle>,
    ) -> Result<(), LoadError> {
        if depth > MAX_DEPTH {
            return Err(invalid("components nested too deeply"));
        }
        let path = reference.path.as_deref().unwrap_or(current_path);
        let part = self.part(path)?;
        let object = part
            .objects
            .get(&reference.object)
            .ok_or_else(|| invalid("missing object"))?;
        let transform = parent * reference.transform;

        for (indices, color) in &object.triangles {
            let vertex = |i: usize| {
                let local = object.vertices.get(i).ok_or_else(|| invalid("bad index"))?;
                Ok::<_, LoadError>(z_up_to_y_up(transform.transform_point3(*local).to_array()))
            };
            out.push(Triangle {
                verts: [
                    vertex(indices[0])?,
                    vertex(indices[1])?,
                    vertex(indices[2])?,
                ],
                uvs: [[0.0; 2]; 3],
                color: color.or(object.color).unwrap_or([0.85; 3]),
                texture: None,
            });
        }

        for component in &object.components {
            self.emit(path, component, transform, depth + 1, out)?;
        }
        Ok(())
    }
}

fn parse_part(xml: impl Read) -> Result<Part, LoadError> {
    let mut reader = Reader::from_reader(BufReader::new(xml));
    let mut buf = Vec::new();

    let mut part = Part::default();
    let mut groups: HashMap<u32, Vec<Color>> = HashMap::new();
    let mut group = 0;
    let mut object_id = 0;
    let mut object = Object::default();

    loop {
        match reader.read_event_into(&mut buf).map_err(invalid)? {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "basematerials" | "colorgroup" => group = required(&e, "id")?,
                "base" => groups
                    .entry(group)
                    .or_default()
                    .push(color(&e, "displaycolor")?),
                "color" => groups.entry(group).or_default().push(color(&e, "color")?),
                "object" => {
                    object_id = required(&e, "id")?;
                    object = Object {
                        color: property(&groups, &e, "pindex"),
                        ..Default::default()
                    };
                }
                "vertex" => object.vertices.push(Vec3::new(
                    required(&e, "x")?,
                    required(&e, "y")?,
                    required(&e, "z")?,
                )),
                "triangle" => object.triangles.push((
                    [
                        required(&e, "v1")?,
                        required(&e, "v2")?,
                        required(&e, "v3")?,
                    ],
                    property(&groups, &e, "p1"),
                )),
                "component" => object.components.push(reference(&e)?),
                "item" => part.items.push(reference(&e)?),
                _ => {}
            },
            Event::End(e) if e.local_name().as_ref() == "object" => {
                part.objects.insert(object_id, std::mem::take(&mut object));
            }
            Event::Eof => return Ok(part),
            _ => {}
        }
        buf.clear();
    }
}

/// Target of the package's thumbnail relationship.
fn thumbnail_target(rels: impl Read) -> Option<String> {
    let mut reader = Reader::from_reader(BufReader::new(rels));
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf).ok()? {
            Event::Start(e) | Event::Empty(e)
                if attribute(&e, "Type").is_some_and(|t| t.ends_with("/metadata/thumbnail")) =>
            {
                return attribute(&e, "Target").map(Cow::into_owned);
            }
            Event::Eof => return None,
            _ => {}
        }
        buf.clear();
    }
}

/// Match the local name so a lookup for `path` also finds `p:path`.
fn attribute<'a>(element: &'a BytesStart, name: &str) -> Option<Cow<'a, str>> {
    element
        .attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .map(|a| a.value)
}

fn required<T: FromStr>(element: &BytesStart, name: &str) -> Result<T, LoadError> {
    attribute(element, name)
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| invalid(format!("bad {name}")))
}

/// `#RRGGBB` with optional alpha.
fn color(element: &BytesStart, name: &str) -> Result<Color, LoadError> {
    attribute(element, name)
        .and_then(|value| u32::from_str_radix(value.get(1..7)?, 16).ok())
        .map(|rgb| [16, 8, 0].map(|shift| (rgb >> shift & 0xff) as f32 / 255.0))
        .ok_or_else(|| invalid(format!("bad {name}")))
}

/// For instance, `pid="5" pindex="0"` picks the first color in group 5.
fn property(groups: &HashMap<u32, Vec<Color>>, element: &BytesStart, index: &str) -> Option<Color> {
    let group = attribute(element, "pid")?.parse().ok()?;
    let index: usize = attribute(element, index)?.parse().ok()?;
    groups.get(&group)?.get(index).copied()
}

fn reference(element: &BytesStart) -> Result<Reference, LoadError> {
    Ok(Reference {
        path: attribute(element, "path").map(|p| p.trim_start_matches('/').to_string()),
        object: required(element, "objectid")?,
        transform: attribute(element, "transform")
            .and_then(|t| transform(&t))
            .unwrap_or(Affine3A::IDENTITY),
    })
}

/// The last three numbers are the translation. In 3MF they make up the
/// last row (row vectors), in glam the last column, so we can pass the
/// twelve numbers to `from_cols_array` in the order we read them.
fn transform(text: &str) -> Option<Affine3A> {
    let mut numbers = text.split_ascii_whitespace();
    let mut matrix = [0.0; 12];
    for value in &mut matrix {
        *value = numbers.next()?.parse().ok()?;
    }
    Some(Affine3A::from_cols_array(&matrix))
}

fn invalid(reason: impl std::fmt::Display) -> LoadError {
    LoadError::InvalidData(format!("3MF: {reason}"))
}
