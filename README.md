# glimpse

![License](https://img.shields.io/badge/license-MIT-blue)
![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-0078D4)
![Rust](https://img.shields.io/badge/rust-stable-orange)

glimpse shows thumbnails of 3D models in **Windows File Explorer** and **KDE Dolphin on Linux**. Here's what a directory of Blockbench models looks like in Explorer.

![Example thumbnails in Windows Explorer](example.png)

The models are from [FrenchKrab/mc-blockbench-models](https://github.com/FrenchKrab/mc-blockbench-models).

## Which files can I preview?

* glTF and Wavefront OBJ (`.gltf`, `.glb`, `.obj`)
* 3MF and STL (`.3mf`, `.stl`)
* Blockbench, Minecraft Java and Bedrock, and Vintage Story (`.bbmodel`, `.json`)
* Hytale (`.blockymodel`), textured from the game's definitions or the PNG beside the model

On Windows there's one omission from the list of extensions in the installer, namely `.obj`. You can still pass an OBJ to `glimpse-cli` on either system. It's also in [Dolphin's list](linux/glimpse.thumbnailer).

## Installation

### Windows

Download and run [`glimpse-setup.exe`](https://github.com/codename-B/glimpse/releases). There's a list of extensions in the installer. Check `.json` for Minecraft or Vintage Story, `.bbmodel` for Blockbench and `.blockymodel` for Hytale. See [INSTALLER.md](INSTALLER.md) if you're building the DLL yourself.

### Linux / KDE Dolphin

You'll need Rust 1.91 or later to build glimpse. For Dolphin you need a release of KDE Frameworks 6 that supports `.thumbnailer` files.

```sh
cargo build --release
sudo install -Dm755 target/release/glimpse-cli /usr/bin/glimpse-cli
sudo install -Dm644 linux/glimpse.thumbnailer /usr/share/thumbnailers/glimpse.thumbnailer
sudo install -Dm644 linux/glimpse-models.xml /usr/share/mime/packages/glimpse-models.xml
sudo update-mime-database /usr/share/mime
```

Enable the thumbnailer in Dolphin's preview settings. The line that does the work in [glimpse.thumbnailer](linux/glimpse.thumbnailer) is

```ini
Exec=glimpse-cli --size %s --output %o -- %i
```

## How it works

On Windows, Explorer loads `glimpse.dll`, which implements [`IThumbnailProvider`](https://learn.microsoft.com/en-us/windows/win32/api/thumbcache/nn-thumbcache-ithumbnailprovider). If you're curious where the Windows and Linux implementations meet, follow either [the provider](src/provider.rs) or [the CLI](src/bin/glimpse.rs) into [renderer.rs](src/renderer.rs). Both pass the same `ModelData` to the renderer.

There's no GPU dependency, which is handy in a VM or over remote desktop.

## Building on Windows

From a checkout with the [Rust](https://rustup.rs/) `stable-x86_64-pc-windows-msvc` toolchain (1.91 or later) run

```powershell
cargo build --release
```

Look in `target\release` for `glimpse.dll` and `glimpse-cli.exe`. If you'd like to register that DLL in place there's a [regsvr32 example](INSTALLER.md#trying-a-local-build).

## Source

A good place to start reading is [get_loaders](src/formats/mod.rs), particularly if you're adding a format. We try loaders that list the file extension first. If none of those loaders recognizes the file we try the whole list in order.

Issues and pull requests welcome. glimpse is [MIT licensed](LICENSE).
