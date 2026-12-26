//! Renders 3D model thumbnails to PNG.
//!
//! Usage: `glimpse-cli [--size <pixels>] [--output <file>] [--render] [--] <model_file> [size]`

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::ExitCode;

const MAX_SIZE: u32 = 2048;
const USAGE: &str =
    "Usage: glimpse-cli [--size <pixels>] [--output <file>] [--render] [--] <model_file> [size]
  --size <pixels>  Thumbnail width and height, 1..2048 (default: 256)
  --output <file>  PNG destination (default: model_file with .png extension)
  -r, --render     Render the mesh even if the file embeds a preview
  --               End of options
  -h, --help       Show this help";

struct Arguments {
    input: PathBuf,
    output: PathBuf,
    size: u32,
    mesh: bool,
}

fn parse_size(value: &OsStr) -> Result<u32, String> {
    value
        .to_str()
        .and_then(|s| s.parse().ok())
        .filter(|size| (1..=MAX_SIZE).contains(size))
        .ok_or_else(|| format!("size must be an integer between 1 and {MAX_SIZE}"))
}

fn parse_arguments(mut args: impl Iterator<Item = OsString>) -> Result<Option<Arguments>, String> {
    let mut size = None;
    let mut output = None;
    let mut mesh = false;
    let mut operands = Vec::new();
    let mut options = true;

    while let Some(arg) = args.next() {
        if !options {
            operands.push(arg);
        } else if arg == "--" {
            options = false;
        } else if arg == "--help" || arg == "-h" {
            return Ok(None);
        } else if arg == "--size" {
            size = Some(parse_size(&args.next().ok_or("--size requires a value")?)?);
        } else if arg == "--output" {
            output = Some(PathBuf::from(
                args.next().ok_or("--output requires a path")?,
            ));
        } else if arg == "--render" || arg == "-r" {
            mesh = true;
        } else if arg.as_encoded_bytes().starts_with(b"-") {
            return Err(format!("unknown option {}", arg.to_string_lossy()));
        } else {
            operands.push(arg);
        }
    }

    let mut operands = operands.into_iter();
    let input = PathBuf::from(operands.next().ok_or("an input model file is required")?);
    if let Some(positional) = operands.next() {
        size = Some(parse_size(&positional)?);
    }

    Ok(Some(Arguments {
        output: output.unwrap_or_else(|| input.with_extension("png")),
        input,
        size: size.unwrap_or(256),
        mesh,
    }))
}

fn render(args: &Arguments) -> Result<(), String> {
    let render = if args.mesh {
        glimpse::renderer::render_mesh_from_path
    } else {
        glimpse::renderer::render_thumbnail_from_path
    };
    let pixels = render(&args.input, args.size, args.size)
        .ok_or("failed to render (unsupported format or no geometry)")?;
    let img = image::RgbaImage::from_raw(args.size, args.size, pixels)
        .expect("pixel buffer size mismatch");

    // Dolphin can pass an output path without a .png extension.
    img.save_with_format(&args.output, image::ImageFormat::Png)
        .map_err(|error| format!("failed to write {}: {error}", args.output.display()))
}

fn main() -> ExitCode {
    match parse_arguments(std::env::args_os().skip(1)) {
        Ok(None) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Some(args)) => match render(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Error: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("Error: {error}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
