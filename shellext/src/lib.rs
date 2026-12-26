//! Gestionnaire IExplorerCommand pour le menu contextuel « moderne » de Windows 11.
//! Chargé par l'Explorateur (via dllhost) grâce au paquet sparse déclaré dans
//! dist\AppxManifest.xml. Il se contente de lancer dotplayer.exe (même dossier).

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::{implement, Interface, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, CLASS_E_CLASSNOTAVAILABLE, E_NOTIMPL, E_POINTER, HMODULE, S_FALSE};
use windows::Win32::System::Com::{IBindCtx, IClassFactory, IClassFactory_Impl, CoTaskMemFree};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IExplorerCommand, IExplorerCommand_Impl, IShellItemArray, SHStrDupW, ECF_DEFAULT, ECS_ENABLED, ECS_HIDDEN,
    SIGDN_FILESYSPATH,
};

pub const CLSID_PLAY: GUID = GUID::from_u128(0x285928b6_cc16_4015_9123_b8cf6be44d7e);
pub const CLSID_ENQUEUE: GUID = GUID::from_u128(0xc6912f7b_3407_4308_a256_2185beb4b2c1);

const AUDIO_EXT: &[&str] = &["mp3", "flac", "wav", "ogg", "oga", "m4a", "aac", "mp4", "alac", "aif", "aiff", "caf", "mka", "webm", "opus"];

static MODULE: AtomicIsize = AtomicIsize::new(0);

#[no_mangle]
extern "system" fn DllMain(hinst: HMODULE, reason: u32, _: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(hinst.0 as isize, Ordering::Relaxed);
    }
    true.into()
}

fn dll_dir() -> PathBuf {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(HMODULE(MODULE.load(Ordering::Relaxed) as *mut c_void), &mut buf) } as usize;
    let p = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
    p.parent().map(|d| d.to_path_buf()).unwrap_or_default()
}

fn dup(s: &str) -> windows::core::Result<PWSTR> {
    let w: Vec<u16> = s.encode_utf16().chain(Some(0)).collect();
    unsafe { SHStrDupW(PCWSTR(w.as_ptr())) }
}

fn paths(items: Option<&IShellItemArray>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Some(items) = items else { return out };
    unsafe {
        let n = items.GetCount().unwrap_or(0);
        for i in 0..n {
            if let Ok(item) = items.GetItemAt(i) {
                if let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                    if let Ok(s) = name.to_string() {
                        out.push(PathBuf::from(s));
                    }
                    CoTaskMemFree(Some(name.0 as *const c_void));
                }
            }
        }
    }
    out
}

fn relevant(p: &PathBuf) -> bool {
    p.is_dir()
        || p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| AUDIO_EXT.contains(&e.to_ascii_lowercase().as_str()))
}

#[implement(IExplorerCommand)]
struct Command {
    enqueue: bool,
}

impl IExplorerCommand_Impl for Command_Impl {
    fn GetTitle(&self, _items: Option<&IShellItemArray>) -> windows::core::Result<PWSTR> {
        // langue de Windows : 10 octets de poids faible de son identifiant
        let langue = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3FF;
        let (lire, ajouter) = match langue {
            0x0C => ("Lire avec Oto Player", "Ajouter à la file Oto Player"),
            0x0A => ("Reproducir con Oto Player", "Añadir a la cola de Oto Player"),
            0x07 => ("Mit Oto Player abspielen", "Zur Oto-Player-Liste hinzufügen"),
            _ => ("Play with Oto Player", "Add to Oto Player queue"),
        };
        dup(if self.enqueue { ajouter } else { lire })
    }

    fn GetIcon(&self, _items: Option<&IShellItemArray>) -> windows::core::Result<PWSTR> {
        let ico = dll_dir().join("dotplayer.ico");
        dup(&ico.to_string_lossy())
    }

    fn GetToolTip(&self, _items: Option<&IShellItemArray>) -> windows::core::Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> windows::core::Result<GUID> {
        Ok(if self.enqueue { CLSID_ENQUEUE } else { CLSID_PLAY })
    }

    fn GetState(&self, items: Option<&IShellItemArray>, ok_to_be_slow: BOOL) -> windows::core::Result<u32> {
        // Sans sélection (fond de dossier) : toujours visible.
        if items.is_none() {
            return Ok(ECS_ENABLED.0 as u32);
        }
        // Vérifier le disque peut être lent : on demande à être rappelé.
        if !ok_to_be_slow.as_bool() {
            return Err(HRESULT(0x8000000Au32 as i32).into()); // E_PENDING
        }
        let ps = paths(items);
        Ok(if ps.iter().any(relevant) { ECS_ENABLED.0 as u32 } else { ECS_HIDDEN.0 as u32 })
    }

    fn Invoke(&self, items: Option<&IShellItemArray>, _bind: Option<&IBindCtx>) -> windows::core::Result<()> {
        let ps: Vec<PathBuf> = paths(items).into_iter().filter(relevant).collect();
        if ps.is_empty() {
            return Ok(());
        }
        let mut cmd = std::process::Command::new(dll_dir().join("dotplayer.exe"));
        if self.enqueue {
            cmd.arg("--enqueue");
        }
        cmd.args(ps);
        let _ = cmd.spawn();
        Ok(())
    }

    fn GetFlags(&self) -> windows::core::Result<u32> {
        Ok(ECF_DEFAULT.0 as u32)
    }

    fn EnumSubCommands(&self) -> windows::core::Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

#[implement(IClassFactory)]
struct Factory {
    enqueue: bool,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Option<&windows::core::IUnknown>,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if outer.is_some() {
            return Err(windows::Win32::Foundation::CLASS_E_NOAGGREGATION.into());
        }
        if ppv.is_null() || riid.is_null() {
            return Err(E_POINTER.into());
        }
        let cmd: IExplorerCommand = Command { enqueue: self.enqueue }.into();
        unsafe { cmd.query(&*riid, ppv).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> windows::core::Result<()> {
        Ok(())
    }
}

#[no_mangle]
unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    if clsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_POINTER;
    }
    *ppv = std::ptr::null_mut();
    let enqueue = match *clsid {
        CLSID_PLAY => false,
        CLSID_ENQUEUE => true,
        _ => return CLASS_E_CLASSNOTAVAILABLE,
    };
    let f: IClassFactory = Factory { enqueue }.into();
    f.query(&*riid, ppv)
}

#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}
