# Installing glimpse on Windows

Download [`glimpse-setup.exe`](https://github.com/codename-B/glimpse/releases) and run it. For your own account you don't need admin rights. The first dialog also has an **Install for all users** option.

The extension list is for Explorer's benefit. For instance, you can have glimpse draw the thumbnails for `.stl` and `.3mf` and still open both in your usual slicer. The other choices are `.gltf`, `.glb`, `.bbmodel`, `.blockymodel` and `.json`. To see the result, pick **Medium**, **Large** or **Extra Large** icons in Explorer.

## Which DLL is Explorer using?

For a per-user install the DLL ends up here

```text
%LOCALAPPDATA%\Programs\glimpse\glimpse.dll
```

There are two bits to the registration. Each extension you picked gets a thumbnail handler, and the COM class for that handler points back to the DLL. You can check the latter by looking up the default value under

```text
HKCU\Software\Classes\CLSID\{A4C82A78-4C33-4420-83C4-F77C8C80514D}\InprocServer32
```

For an all-users install substitute `HKLM` for `HKCU` and look in Program Files for the DLL.

Even with the right path here you can still be running the previous build. Renaming a DLL on disk doesn't unload it from Explorer. That's why, on upgrading, you sometimes get a prompt to restart Explorer. If you're still seeing the old version, or if nothing shows up at all, try restarting Explorer.

A model drawn in a single color is a different problem. If all glimpse gets is a stream of bytes, it has no way of knowing which directory to look in for a separate texture file.

## Uninstalling

Use **Add or Remove Programs** in Windows Settings or run the uninstaller in the same directory as the DLL. It removes the registry entries and the DLL. Here too you may get the prompt to restart Explorer if it's still using the file.

## Trying a local build

Install [Rust](https://rustup.rs/) 1.91 or later with the `stable-x86_64-pc-windows-msvc` toolchain. From the root of the checkout run

```powershell
cargo build --release
regsvr32 target\release\glimpse.dll
```

This registers the DLL for your account right where you built it. Nothing gets copied. In particular, if you run `cargo clean` you've just pointed Explorer at a file that may no longer exist. Unregister it first with

```powershell
regsvr32 /u target\release\glimpse.dll
```

## Building the installer

For this you need [Inno Setup 6](https://jrsoftware.org/isinfo.php) as well. The registration step above isn't needed.

```powershell
cargo build --release
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\glimpse.iss
```

The result is `target\installer\glimpse-setup.exe`.
