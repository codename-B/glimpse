//! Reads binary and ASCII STL files.

use super::shared::z_up_to_y_up;
use super::{FormatLoader, LoadError, LoadResult, ModelData, Triangle, Vec3};

const HEADER: usize = 84;
const FACET: usize = 50;

pub struct StlLoader;

impl FormatLoader for StlLoader {
    fn name(&self) -> &'static str {
        "STL"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["stl"]
    }

    fn can_load(&self, data: &[u8], extension: Option<&str>) -> bool {
        extension == Some("stl") || is_binary(data) || is_ascii(data)
    }

    fn load_from_bytes(&self, data: &[u8]) -> LoadResult {
        let vertices = if is_ascii(data) {
            ascii_vertices(data)
        } else {
            binary_vertices(data)
        };

        let triangles: Vec<Triangle> = vertices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|verts| Triangle {
                verts: verts.map(z_up_to_y_up),
                uvs: [[0.0; 2]; 3],
                color: [0.85; 3],
                texture: None,
            })
            .collect();

        if triangles.is_empty() {
            return Err(LoadError::NoGeometry);
        }
        Ok(ModelData {
            triangles,
            preview: None,
        })
    }
}

/// 80 bytes of header, a u32 count, then 50 bytes per facet.
fn is_binary(data: &[u8]) -> bool {
    data.get(80..HEADER).is_some_and(|count| {
        let count = u32::from_le_bytes(count.try_into().unwrap()) as usize;
        data.len() == HEADER + count * FACET
    })
}

// A binary STL can start with "solid" too.
fn is_ascii(data: &[u8]) -> bool {
    let head = &data[..data.len().min(1024)];
    !is_binary(data) && head.starts_with(b"solid") && head.windows(5).any(|w| w == b"facet")
}

fn binary_vertices(data: &[u8]) -> Vec<Vec3> {
    data.get(HEADER..)
        .unwrap_or_default()
        .as_chunks::<FACET>()
        .0
        .iter()
        .flat_map(|facet| facet[12..48].as_chunks::<12>().0)
        .map(|vertex| {
            let coords = vertex.as_chunks::<4>().0;
            [0, 1, 2].map(|i| f32::from_le_bytes(coords[i]))
        })
        .collect()
}

fn ascii_vertices(data: &[u8]) -> Vec<Vec3> {
    String::from_utf8_lossy(data)
        .lines()
        .filter_map(|line| line.trim().strip_prefix("vertex"))
        .filter_map(|coords| {
            let mut numbers = coords.split_ascii_whitespace().map(str::parse);
            Some([
                numbers.next()?.ok()?,
                numbers.next()?.ok()?,
                numbers.next()?.ok()?,
            ])
        })
        .collect()
}
