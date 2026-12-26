//! COM server exports for Windows Explorer.

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;

use crate::{provider, registry};

// DllRegisterServer needs the path to this DLL.
#[no_mangle]
#[allow(non_snake_case)]
unsafe extern "system" fn DllMain(hinst: HMODULE, _reason: u32, _reserved: *mut c_void) -> BOOL {
    registry::MODULE.store(hinst.0, Ordering::Relaxed);
    BOOL::from(true)
}

/// The CLSID for the thumbnail handler COM object.
/// Replace with a unique GUID if redistributing.
///
/// # Examples
/// ```
/// let _ = glimpse::server::CLSID_GLTF_THUMBNAIL;
/// ```
// {A4C82A78-4C33-4420-83C4-F77C8C80514D}
pub const CLSID_GLTF_THUMBNAIL: GUID = GUID {
    data1: 0xA4C82A78,
    data2: 0x4C33,
    data3: 0x4420,
    data4: [0x83, 0xC4, 0xF7, 0x7C, 0x8C, 0x80, 0x51, 0x4D],
};

/// Tracks the global count of live COM objects and server locks.
///
/// # Examples
/// ```
/// use std::sync::atomic::Ordering;
///
/// let _ = glimpse::server::LOCK_COUNT.load(Ordering::Relaxed);
/// ```
pub static LOCK_COUNT: AtomicU32 = AtomicU32::new(0);

// ---------------------------------------------------------------------------
// COM class factory
// ---------------------------------------------------------------------------

#[windows::core::implement(IClassFactory)]
struct GltfClassFactory {}

impl IClassFactory_Impl for GltfClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: windows_core::Ref<'_, IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        unsafe {
            if ppvobject.is_null() {
                return Err(E_POINTER.into());
            }
            *ppvobject = std::ptr::null_mut();

            // Aggregation not supported
            if !punkouter.is_null() {
                return Err(HRESULT(0x80040110u32 as i32).into()); // CLASS_E_NOAGGREGATION
            }

            let provider = provider::GltfThumbnailProvider::new();
            let hr = provider::query_interface_for_provider(&provider, riid, ppvobject);
            if hr.is_ok() {
                LOCK_COUNT.fetch_add(1, Ordering::Relaxed);
                Ok(())
            } else {
                Err(hr.into())
            }
        }
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() {
            LOCK_COUNT.fetch_add(1, Ordering::Relaxed);
        } else {
            LOCK_COUNT.fetch_sub(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// DLL exports
// ---------------------------------------------------------------------------

/// Called by COM runtime to obtain a class factory for the given CLSID.
#[no_mangle]
unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() {
        return E_POINTER;
    }
    *ppv = std::ptr::null_mut();

    if rclsid.is_null() || *rclsid != CLSID_GLTF_THUMBNAIL {
        return HRESULT(0x80040111u32 as i32); // CLASS_E_CLASSNOTAVAILABLE
    }

    let factory = GltfClassFactory {};
    let unknown: IUnknown = factory.into();
    unsafe { unknown.query(&*riid, ppv) }
}

/// Called by COM runtime to check if this DLL can be unloaded from memory.
#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LOCK_COUNT.load(Ordering::Relaxed) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

/// Called by `regsvr32 glimpse.dll`. Registration is per user.
#[no_mangle]
extern "system" fn DllRegisterServer() -> HRESULT {
    registry::register().into()
}

#[no_mangle]
extern "system" fn DllUnregisterServer() -> HRESULT {
    registry::unregister();
    S_OK
}
