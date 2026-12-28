//! Renders thumbnails of 3D models on the CPU.
//!
//! The renderer and CLI run on Windows and Linux. They read glTF/GLB, Wavefront
//! OBJ, STL, 3MF, Blockbench (.bbmodel), Minecraft Java and Bedrock (.json),
//! Vintage Story (.json), and Hytale (.blockymodel) models.
//!
//! On Windows, File Explorer calls the COM server exported by the library.
//! On Linux, Dolphin runs `glimpse-cli`.
//!
//! # Build
//! ```text
//! cargo build --release
//! ```
//!
//! # Install
//! See the [Windows installer notes](https://github.com/codename-B/glimpse/blob/HEAD/INSTALLER.md)
//! or the [Dolphin setup instructions](https://github.com/codename-B/glimpse#linux--kde-dolphin).
//!
//! # Examples
//! ```no_run
//! use glimpse::renderer;
//!
//! let pixels = renderer::render_thumbnail(b"", None, 64, 64);
//! assert!(pixels.is_none());
//! ```

// COM macros intentionally wrap unsafe boilerplate so callers don't have to.
#![allow(clippy::macro_metavars_in_unsafe)]

// COM abstraction layer - must be declared first for macro availability
#[cfg(windows)]
#[macro_use]
pub mod com;

pub mod formats;
#[cfg(windows)]
pub mod provider;
#[cfg(windows)]
pub mod registry;
pub mod renderer;
#[cfg(windows)]
pub mod server;
