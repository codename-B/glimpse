//! Integration tests for multi-format model loading.
//!
//! Tests the format detection and loading for glTF, Blockbench, and Vintage Story formats.
//!
//! # Running tests that require model files
//!
//! Some tests are ignored by default because they require test model files. To run them,
//! provide your own `test.bbmodel`, `test.gltf`, and/or `test.json` files in the project
//! root, then run:
//!
//! ```text
//! cargo test -- --ignored
//! ```

use std::path::Path;

use glimpse::formats::{self, FormatLoader, LoadError};
use glimpse::renderer;

/// Helper to save RGBA pixels as PNG for visual inspection
fn save_test_png(pixels: &[u8], width: u32, height: u32, filename: &str) {
    use image::{ImageBuffer, Rgba};

    let img: ImageBuffer<Rgba<u8>, _> = ImageBuffer::from_raw(width, height, pixels.to_vec())
        .expect("Failed to create image buffer");
    img.save(filename).expect("Failed to save test PNG");
}

// ===========================================================================
// Format detection tests
// ===========================================================================

#[test]
fn test_format_detection_handles_utf8_sample_boundaries() {
    // Multibyte character straddles limit
    for limit in [2000, 4000] {
        let data = format!("{{\"name\":\"{}é模型\"}}", "x".repeat(limit - 10));
        for loader in formats::get_loaders() {
            assert!(!loader.can_load(data.as_bytes(), None));
        }
        assert!(formats::find_loader(data.as_bytes(), Some("json")).is_none());
    }
}

#[test]
fn test_gltf_loader_detection_glb_magic() {
    let loader = formats::gltf::GltfLoader;

    // GLB magic bytes: "glTF"
    let glb_data = b"glTF\x02\x00\x00\x00";
    assert!(loader.can_load(glb_data, None));
    assert!(loader.can_load(glb_data, Some("glb")));
}

#[test]
fn test_gltf_loader_detection_by_extension() {
    let loader = formats::gltf::GltfLoader;

    let random_data = b"not gltf data at all";
    assert!(loader.can_load(random_data, Some("gltf")));
    assert!(loader.can_load(random_data, Some("glb")));
    assert!(loader.can_load(random_data, Some("GLTF"))); // case insensitive
}

#[test]
fn test_bbmodel_loader_detection() {
    let loader = formats::bbmodel::BbmodelLoader;

    // Minimal Blockbench file structure
    let bbmodel_data = br#"{"meta":{"format_version":"4.0"},"elements":[]}"#;
    assert!(loader.can_load(bbmodel_data, Some("bbmodel")));
    assert!(loader.can_load(bbmodel_data, None)); // Should detect by content
}

#[test]
fn test_vintagestory_loader_detection() {
    let loader = formats::vintagestory::VintageStoryLoader;

    // Minimal Vintage Story model structure
    let vs_data = br#"{"elements":[{"from":[0,0,0],"to":[1,1,1],"faces":{"north":{}}}]}"#;
    assert!(loader.can_load(vs_data, Some("json")));
}

#[test]
fn test_vintagestory_loader_rejects_non_vs_json() {
    let loader = formats::vintagestory::VintageStoryLoader;

    // Regular JSON that's not a VS model
    let package_json = br#"{"name":"test","version":"1.0.0"}"#;
    assert!(!loader.can_load(package_json, Some("json")));

    // JSON without elements
    let config_json = br#"{"textures":{"base":"texture.png"}}"#;
    assert!(!loader.can_load(config_json, Some("json")));
}

// ===========================================================================
// Loader trait tests
// ===========================================================================

// ===========================================================================
// Blockbench parsing tests (synthetic data)
// ===========================================================================

#[test]
fn test_bbmodel_parse_simple_cube() {
    let bbmodel = br#"{
        "meta": {"format_version": "4.0"},
        "resolution": {"width": 16, "height": 16},
        "textures": [{
            "name": "pixel.png",
            "source": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAEElEQVR4AQEFAPr/AP////8J+wP9o9FJCgAAAABJRU5ErkJggg==",
            "width": 1,
            "height": 1,
            "uv_width": 16,
            "uv_height": 16
        }],
        "elements": [{
            "from": [0, 0, 0],
            "to": [16, 16, 16],
            "faces": {
                "north": {"uv": [0, 0, 16, 16], "texture": 0},
                "south": {"uv": [0, 0, 16, 16], "texture": 0},
                "east": {"uv": [0, 0, 16, 16], "texture": 0},
                "west": {"uv": [0, 0, 16, 16], "texture": 0},
                "up": {"uv": [0, 0, 16, 16], "texture": 0},
                "down": {"uv": [0, 0, 16, 16], "texture": 0}
            }
        }]
    }"#;

    let loader = formats::bbmodel::BbmodelLoader;
    let result = loader.load_from_bytes(bbmodel);
    assert!(
        result.is_ok(),
        "Failed to parse bbmodel: {:?}",
        result.err()
    );

    let model = result.unwrap();
    // One cube = 6 faces = 12 triangles
    assert_eq!(model.triangles.len(), 12);
}

#[test]
fn test_bbmodel_empty_elements() {
    let bbmodel = br#"{
        "meta": {"format_version": "4.0"},
        "elements": []
    }"#;

    let loader = formats::bbmodel::BbmodelLoader;
    let result = loader.load_from_bytes(bbmodel);
    assert!(matches!(result, Err(LoadError::NoGeometry)));
}

#[test]
fn test_bbmodel_vintagestory_format_uses_xyz_order() {
    let bbmodel = br#"{
        "meta": {"format_version": "4.0", "model_format": "formatVS"},
        "elements": [{
            "from": [0, 0, 0],
            "to": [4, 1, 1],
            "rotation": [90, 90, 0],
            "origin": [0, 0, 0],
            "faces": {
                "north": {"uv": [0, 0, 1, 1], "texture": 0},
                "south": {"uv": [0, 0, 1, 1], "texture": 0}
            }
        }]
    }"#;

    let model = formats::bbmodel::BbmodelLoader
        .load_from_bytes(bbmodel)
        .unwrap();
    let extent = |axis: usize| {
        let values = model
            .triangles
            .iter()
            .flat_map(|t| t.verts.iter().map(move |v| v[axis]));
        let (min, max) = values.fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        max - min
    };

    // XYZ stands it upright
    assert!(extent(1) > extent(2));
}

// ===========================================================================
// Vintage Story parsing tests (synthetic data)
// ===========================================================================

#[test]
fn test_vintagestory_parse_simple_cube() {
    let vs_model = br#"{
        "elements": [{
            "from": [0, 0, 0],
            "to": [16, 16, 16],
            "faces": {
                "north": {},
                "south": {},
                "east": {},
                "west": {},
                "up": {},
                "down": {}
            }
        }]
    }"#;

    let loader = formats::vintagestory::VintageStoryLoader;
    let result = loader.load_from_bytes(vs_model);
    assert!(
        result.is_ok(),
        "Failed to parse VS model: {:?}",
        result.err()
    );

    let model = result.unwrap();
    // One cube = 6 faces = 12 triangles
    assert_eq!(model.triangles.len(), 12);
}

#[test]
fn test_vintagestory_with_comments() {
    // Vintage Story uses JSON5 which supports comments
    let vs_model = br#"{
        // This is a comment
        "elements": [{
            "from": [0, 0, 0],
            "to": [8, 8, 8],
            "faces": {
                "north": {},
                "south": {}
            }
        }]
    }"#;

    let loader = formats::vintagestory::VintageStoryLoader;
    let result = loader.load_from_bytes(vs_model);
    assert!(
        result.is_ok(),
        "JSON5 comments should be supported: {:?}",
        result.err()
    );
}

#[test]
fn test_vintagestory_with_rotation() {
    let vs_model = br#"{
        "elements": [{
            "from": [0, 0, 0],
            "to": [16, 16, 16],
            "rotationX": 45,
            "rotationY": 90,
            "rotationOrigin": [8, 8, 8],
            "faces": {
                "north": {},
                "up": {}
            }
        }]
    }"#;

    let loader = formats::vintagestory::VintageStoryLoader;
    let result = loader.load_from_bytes(vs_model);
    assert!(
        result.is_ok(),
        "Rotation should be parsed: {:?}",
        result.err()
    );
}

#[test]
fn test_vintagestory_missing_rotation_origin_is_zero() {
    let vs_model = br#"{
        "elements": [{
            "from": [4, 0, 0],
            "to": [8, 2, 2],
            "rotationY": 180,
            "faces": {
                "north": {},
                "south": {}
            }
        }]
    }"#;

    let model = formats::vintagestory::VintageStoryLoader
        .load_from_bytes(vs_model)
        .unwrap();

    // Half turn flips X sign
    assert!(model
        .triangles
        .iter()
        .all(|t| t.verts.iter().all(|v| v[0] < 0.0)));
}

// ===========================================================================
// Auto-detection tests
// ===========================================================================

#[test]
fn test_find_loader_by_extension() {
    let glb_data = b"glTF\x02\x00\x00\x00";

    let loader = formats::find_loader(glb_data, Some("glb"));
    assert!(loader.is_some());
    assert_eq!(loader.unwrap().name(), "glTF");

    let loader = formats::find_loader(b"anything", Some("bbmodel"));
    assert!(loader.is_some());
    assert_eq!(loader.unwrap().name(), "Blockbench");
}

#[test]
fn test_find_loader_by_content() {
    // GLB magic should be detected without extension
    let glb_data = b"glTF\x02\x00\x00\x00extra data here";
    let loader = formats::find_loader(glb_data, None);
    assert!(loader.is_some());
    assert_eq!(loader.unwrap().name(), "glTF");
}

#[test]
fn test_load_model_unknown_format() {
    let random_data = b"this is not any known model format";
    let result = formats::load_model(random_data, None);
    assert!(matches!(result, Err(LoadError::UnrecognizedFormat)));
}

#[test]
#[ignore] // Requires test.bbmodel and test.json — provide your own model files to run
fn test_auto_detection_without_extension() {
    // Tests what happens when Windows calls IInitializeWithStream
    // which provides bytes but NO filename/extension

    let bbmodel_path = Path::new("test.bbmodel");
    if bbmodel_path.exists() {
        let data = std::fs::read(bbmodel_path).expect("Failed to read test.bbmodel");
        let loader = formats::bbmodel::BbmodelLoader;
        assert!(
            loader.can_load(&data, None),
            "bbmodel should be detectable without extension"
        );
        assert!(
            renderer::render_thumbnail(&data, None, 128, 128).is_some(),
            "bbmodel should render without extension hint"
        );
    }

    let json_path = Path::new("test.json");
    if json_path.exists() {
        let data = std::fs::read(json_path).expect("Failed to read test.json");
        let loader = formats::vintagestory::VintageStoryLoader;
        // VS json detection requires extension hint (json is too generic)
        let can_load_no_ext = loader.can_load(&data, None);
        println!("  VS json can_load(None): {}", can_load_no_ext);
    }
}

// ===========================================================================
// Renderer integration tests (synthetic data)
// ===========================================================================

#[test]
fn test_render_bbmodel_cube() {
    let bbmodel = br#"{
        "meta": {"format_version": "4.0"},
        "resolution": {"width": 16, "height": 16},
        "textures": [{
            "name": "gray.png",
            "source": "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAEElEQVR4AQEFAPr/AP////8J+wP9o9FJCgAAAABJRU5ErkJggg==",
            "width": 1,
            "height": 1,
            "uv_width": 16,
            "uv_height": 16
        }],
        "elements": [{
            "from": [0, 0, 0],
            "to": [16, 16, 16],
            "faces": {
                "north": {"uv": [0, 0, 16, 16], "texture": 0},
                "south": {"uv": [0, 0, 16, 16], "texture": 0},
                "east": {"uv": [0, 0, 16, 16], "texture": 0},
                "west": {"uv": [0, 0, 16, 16], "texture": 0},
                "up": {"uv": [0, 0, 16, 16], "texture": 0},
                "down": {"uv": [0, 0, 16, 16], "texture": 0}
            }
        }]
    }"#;

    let result = renderer::render_thumbnail(bbmodel, Some("bbmodel"), 128, 128);
    assert!(result.is_some(), "Rendering bbmodel should produce pixels");

    let pixels = result.unwrap();
    assert_eq!(pixels.len(), 128 * 128 * 4);

    let non_black_pixels = pixels
        .chunks(4)
        .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
        .count();
    assert!(
        non_black_pixels > 100,
        "Should have rendered visible content"
    );
}

#[test]
fn test_render_vintagestory_cube() {
    let vs_model = br#"{
        "elements": [{
            "from": [0, 0, 0],
            "to": [16, 16, 16],
            "faces": {
                "north": {},
                "south": {},
                "east": {},
                "west": {},
                "up": {},
                "down": {}
            }
        }]
    }"#;

    let result = renderer::render_thumbnail(vs_model, Some("json"), 128, 128);
    assert!(result.is_some(), "Rendering VS model should produce pixels");

    let pixels = result.unwrap();
    assert_eq!(pixels.len(), 128 * 128 * 4);

    let non_black_pixels = pixels
        .chunks(4)
        .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
        .count();
    assert!(
        non_black_pixels > 100,
        "Should have rendered visible content"
    );
}

// ===========================================================================
// Real file tests — ignored by default, provide your own models to run
// ===========================================================================

#[test]
#[ignore] // Requires test.bbmodel — provide your own model file to run
fn test_real_bbmodel() {
    let path = Path::new("test.bbmodel");
    if !path.exists() {
        println!("Skipping test - test.bbmodel not found");
        return;
    }

    let data = std::fs::read(path).expect("Failed to read test.bbmodel");
    let loader = formats::bbmodel::BbmodelLoader;

    let result = loader.load_from_bytes(&data);
    assert!(
        result.is_ok(),
        "Failed to parse test.bbmodel: {:?}",
        result.err()
    );

    let model = result.unwrap();
    assert!(!model.triangles.is_empty(), "Should have triangles");

    // Verify textures loaded
    let textured = model
        .triangles
        .iter()
        .filter(|t| t.texture.is_some())
        .count();
    assert!(textured > 0, "Should have textured triangles");

    // Render via path and bytes
    let pixels = renderer::render_thumbnail_from_path(path, 256, 256);
    assert!(pixels.is_some(), "render from path failed");

    let pixels_bytes = renderer::render_thumbnail(&data, Some("bbmodel"), 256, 256);
    assert!(pixels_bytes.is_some(), "render from bytes failed");

    let pixels = pixels.unwrap();
    let non_black = pixels
        .chunks(4)
        .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
        .count();
    assert!(non_black > 1000, "Should have significant rendered content");

    save_test_png(&pixels, 256, 256, "test_output_test_bb.png");
}

#[test]
#[ignore] // Requires test.json — provide your own Vintage Story model to run
fn test_real_vs_json() {
    let path = Path::new("test.json");
    if !path.exists() {
        println!("Skipping test - test.json not found");
        return;
    }

    let data = std::fs::read(path).expect("Failed to read test.json");
    let loader = formats::vintagestory::VintageStoryLoader;

    assert!(loader.can_load(&data, Some("json")));

    let result = loader.load_from_bytes(&data);
    assert!(
        result.is_ok(),
        "Failed to parse test.json: {:?}",
        result.err()
    );

    let model = result.unwrap();
    assert!(!model.triangles.is_empty(), "Should have triangles");

    let pixels = renderer::render_thumbnail(&data, Some("json"), 256, 256);
    assert!(pixels.is_some(), "render failed for test.json");

    let pixels = pixels.unwrap();
    let non_black = pixels
        .chunks(4)
        .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
        .count();
    assert!(non_black > 1000, "Should have significant rendered content");

    save_test_png(&pixels, 256, 256, "test_output_test_vs.png");
}

#[test]
#[ignore] // Requires test.gltf — provide your own glTF model to run
fn test_real_gltf() {
    let path = Path::new("test.gltf");
    if !path.exists() {
        println!("Skipping test - test.gltf not found");
        return;
    }

    let data = std::fs::read(path).expect("Failed to read test.gltf");
    let loader = formats::gltf::GltfLoader;

    assert!(loader.can_load(&data, Some("gltf")));

    let result = loader.load_from_bytes(&data);
    assert!(
        result.is_ok(),
        "Failed to parse test.gltf: {:?}",
        result.err()
    );

    let model = result.unwrap();
    assert!(!model.triangles.is_empty(), "Should have triangles");

    let pixels = renderer::render_thumbnail_from_path(path, 256, 256);
    assert!(pixels.is_some(), "render failed for test.gltf");

    let pixels = pixels.unwrap();
    let non_black = pixels
        .chunks(4)
        .filter(|p| p[0] > 0 || p[1] > 0 || p[2] > 0)
        .count();
    assert!(non_black > 100, "Should have rendered content");

    save_test_png(&pixels, 256, 256, "test_output_test_gltf.png");
}

// ============================================================================
// STL and 3MF
// ============================================================================

fn binary_stl() -> Vec<u8> {
    let mut data = vec![0u8; 80];
    data.extend(1u32.to_le_bytes());
    let floats = [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0f32,
    ];
    data.extend(floats.iter().flat_map(|f| f.to_le_bytes()));
    data.extend([0u8; 2]);
    data
}

const ASCII_STL: &[u8] = b"solid t
 facet normal 0 0 0
  outer loop
   vertex 0 0 0
   vertex 1 0 0
   vertex 0 0 1
  endloop
 endfacet
endsolid t";

#[test]
fn test_stl_binary_and_ascii_are_z_up() {
    for data in [&binary_stl()[..], ASCII_STL] {
        let loader = formats::find_loader(data, None).unwrap();
        assert_eq!(loader.name(), "STL");

        let model = loader.load_from_bytes(data).unwrap();
        assert_eq!(model.triangles.len(), 1);
        assert_eq!(model.triangles[0].verts[2], [0.0, 1.0, 0.0]);
    }
}

fn make_3mf(model: &str) -> Vec<u8> {
    make_3mf_with(&[("3D/3dmodel.model", model.as_bytes())])
}

fn make_3mf_with(files: &[(&str, &[u8])]) -> Vec<u8> {
    use std::io::Write;

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, contents) in files {
        zip.start_file(*name, stored).unwrap();
        zip.write_all(contents).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn test_3mf_components_transforms_and_colors() {
    let data = make_3mf(
        r##"<?xml version="1.0"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
 <resources>
  <basematerials id="5"><base name="red" displaycolor="#FF0000"/></basematerials>
  <object id="1" type="model" pid="5" pindex="0">
   <mesh>
    <vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="0" z="1"/></vertices>
    <triangles><triangle v1="0" v2="1" v3="2"/></triangles>
   </mesh>
  </object>
  <object id="2" type="model">
   <components><component objectid="1" transform="1 0 0 0 1 0 0 0 1 10 0 0"/></components>
  </object>
 </resources>
 <build><item objectid="1"/><item objectid="2" transform="2 0 0 0 2 0 0 0 2 0 0 0"/></build>
</model>"##,
    );

    let loader = formats::find_loader(&data, None).unwrap();
    assert_eq!(loader.name(), "3MF");

    let model = loader.load_from_bytes(&data).unwrap();
    assert_eq!(model.triangles.len(), 2);
    assert_eq!(model.triangles[0].color, [1.0, 0.0, 0.0]);
    assert_eq!(model.triangles[0].verts[2], [0.0, 1.0, 0.0]);
    // The build item scales the translation too (10 × 2).
    assert_eq!(model.triangles[1].verts[0], [20.0, 0.0, 0.0]);
    assert_eq!(model.triangles[1].verts[2], [20.0, 2.0, 0.0]);
}

#[test]
fn test_3mf_uses_package_thumbnail() {
    let red = image::Rgba([255, 0, 0, 255]);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(8, 4, red)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let rels = br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
 <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
 <Relationship Target="/Metadata/thumbnail.png" Id="rel1" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail"/>
</Relationships>"#;
    let data = make_3mf_with(&[
        ("_rels/.rels", rels),
        ("Metadata/thumbnail.png", png.get_ref()),
    ]);

    let pixels = renderer::render_thumbnail(&data, Some("3mf"), 16, 16).unwrap();
    let pixel = |x: usize, y: usize| &pixels[(y * 16 + x) * 4..][..4];

    // A 2:1 preview fills rows 4..12.
    assert_eq!(pixel(8, 8), [255, 0, 0, 255]);
    assert_eq!(pixel(8, 1), [0, 0, 0, 0]);
}

const BLOCKYMODEL: &str = r#"{"nodes": [{
  "name": "Body",
  "position": {"x": 0, "y": 0, "z": 0},
  "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
  "shape": {
    "type": "box", "visible": true,
    "offset": {"x": 0, "y": 1, "z": 0},
    "stretch": {"x": 1, "y": 1, "z": 1},
    "settings": {"size": {"x": 2, "y": 2, "z": 2}},
    "textureLayout": {"front": {"offset": {"x": 4, "y": 8}, "mirror": {"x": false, "y": false}, "angle": 90}}
  },
  "children": [{
    "name": "Flap",
    "position": {"x": 3, "y": 0, "z": 0},
    "orientation": {"x": 0, "y": 0, "z": 0, "w": 1},
    "shape": {
      "type": "quad", "visible": true,
      "offset": {"x": 0, "y": 0, "z": 0},
      "stretch": {"x": 1, "y": 1, "z": 1},
      "settings": {"size": {"x": 2, "y": 2}, "normal": "+Z"},
      "textureLayout": {"front": {"offset": {"x": 0, "y": 0}, "mirror": {"x": false, "y": false}, "angle": 0}}
    }
  }]
}]}"#;

#[test]
fn test_hytale_nodes_and_rotated_uvs() {
    let loader = formats::find_loader(BLOCKYMODEL.as_bytes(), None).unwrap();
    assert_eq!(loader.name(), "Hytale");

    let model = loader.load_from_bytes(BLOCKYMODEL.as_bytes()).unwrap();
    assert_eq!(model.triangles.len(), 4);
    let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);

    // The model is turned to face the camera, so +Z becomes -Z.
    let front = &model.triangles[0];
    assert!(close(front.verts[0], [1.0, 2.0, -1.0]));
    assert_eq!(front.uvs, [[4.0, 8.0], [4.0, 10.0], [2.0, 10.0]]);

    // The child sits 3 right of the box centre, not of its pivot.
    assert!(close(model.triangles[2].verts[0], [-2.0, 2.0, 0.0]));
}

#[test]
fn test_hytale_texture_is_found_beside_model() {
    let dir = std::env::temp_dir().join(format!("glimpse-hytale-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("Chest_Open.blockymodel"), BLOCKYMODEL).unwrap();
    for (name, width) in [("Bed_Texture.png", 4), ("Chest_Texture.png", 8)] {
        image::RgbaImage::new(width, 2)
            .save(dir.join(name))
            .unwrap();
    }

    let model = formats::load_model_from_path(&dir.join("Chest_Open.blockymodel")).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let texture = model.triangles[0].texture.as_ref().unwrap();
    assert_eq!(texture.width, 8);
    assert_eq!(model.triangles[0].uvs[0], [0.5, 4.0]);
}

#[test]
fn test_hytale_game_model_uses_definitions() {
    let common = std::env::temp_dir()
        .join(format!("glimpse-hytale-assets-{}", std::process::id()))
        .join("Common");
    let models = common.join("NPC/Intelligent/Trork/Models");
    std::fs::create_dir_all(models.join("Model_Textures")).unwrap();
    std::fs::create_dir_all(models.join("Attachments/Eyes")).unwrap();
    std::fs::write(models.join("Model.blockymodel"), BLOCKYMODEL).unwrap();
    std::fs::write(
        models.join("Attachments/Eyes/Eyes.blockymodel"),
        BLOCKYMODEL,
    )
    .unwrap();
    for (name, width) in [("Model_Texture.png", 4), ("Model_Textures/Green.png", 8)] {
        image::RgbaImage::new(width, 2)
            .save(models.join(name))
            .unwrap();
    }

    let model = formats::load_model_from_path(&models.join("Model.blockymodel")).unwrap();
    std::fs::remove_dir_all(common.parent().unwrap()).unwrap();

    // The definition picks the green skin and attaches the eyes.
    assert_eq!(model.triangles[0].texture.as_ref().unwrap().width, 8);
    assert_eq!(model.triangles.len(), 8);
}
