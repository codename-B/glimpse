//! Per-user registration of the thumbnail handler.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};

use windows::core::{Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{
    IThumbnailProvider, SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
};

use crate::server::CLSID_GLTF_THUMBNAIL;

const EXTENSIONS: [&str; 7] = [
    ".gltf",
    ".glb",
    ".bbmodel",
    ".blockymodel",
    ".json",
    ".stl",
    ".3mf",
];

/// The module handle passed to `DllMain`.
pub static MODULE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// Register both the class and its thumbnail handlers in `HKCU\Software\Classes`.
pub fn register() -> Result<()> {
    let clsid = format!("{{{CLSID_GLTF_THUMBNAIL:?}}}");
    let class = class_key();
    let server = format!(r"{class}\InprocServer32");

    set_string(&class, None, "glimpse Thumbnail Provider")?;
    // We need the model's path to find external textures.
    set_value(
        &class,
        Some("DisableProcessIsolation"),
        REG_DWORD,
        &1u32.to_le_bytes(),
    )?;
    set_string(&server, None, &module_path())?;
    set_string(&server, Some("ThreadingModel"), "Both")?;
    for key in handler_keys() {
        set_string(&key, None, &clsid)?;
    }

    notify_shell();
    Ok(())
}

/// Removes the COM class and the current thumbnail handler keys.
pub fn unregister() {
    for key in handler_keys().into_iter().chain([class_key()]) {
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key));
        }
    }
    notify_shell();
}

fn class_key() -> String {
    format!(r"Software\Classes\CLSID\{{{CLSID_GLTF_THUMBNAIL:?}}}")
}

/// Include each extension and, if it has one, its registered file class.
fn handler_keys() -> Vec<String> {
    let handler = format!(r"ShellEx\{{{:?}}}", IThumbnailProvider::IID);
    EXTENSIONS
        .iter()
        .flat_map(|ext| std::iter::once(ext.to_string()).chain(file_class(ext)))
        .map(|class| format!(r"Software\Classes\{class}\{handler}"))
        .collect()
}

fn file_class(extension: &str) -> Option<String> {
    let mut buf = [0u16; 260];
    let mut size = std::mem::size_of_val(&buf) as u32;
    unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            &HSTRING::from(extension),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    let class = String::from_utf16_lossy(&buf[..size as usize / 2 - 1]);
    (!class.is_empty()).then_some(class)
}

fn module_path() -> String {
    let mut buf = [0u16; 1024];
    let module = HMODULE(MODULE.load(Ordering::Relaxed));
    let len = unsafe { GetModuleFileNameW(Some(module), &mut buf) };
    String::from_utf16_lossy(&buf[..len as usize])
}

fn set_string(key: &str, name: Option<&str>, value: &str) -> Result<()> {
    let wide: Vec<u8> = value
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    set_value(key, name, REG_SZ, &wide)
}

fn set_value(key: &str, name: Option<&str>, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<()> {
    let name = name.map(HSTRING::from);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr())),
            kind.0,
            Some(data.as_ptr().cast()),
            data.len() as u32,
        )
        .ok()
    }
}

fn notify_shell() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}
