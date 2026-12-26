//! Intégration Windows : menu clic droit de l'Explorateur, instance unique,
//! icône, contrôles média système (SMTC : touches média + panneau Windows).

use crate::f;
use crate::langue::{self, tr, Langue};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Duration;
use winreg::enums::*;
use winreg::RegKey;

// Le nom affiché. Les autres « DotPlayer » (clés du registre, paquet, certificat, fichier publié) restent :
/// les versions installées avant le changement de nom les cherchent.
pub const APP: &str = "Oto Player";
/// Nom du dossier de %APPDATA% où eframe garde la file et les réglages.
pub const DONNEES: &str = "DotPlayer";
const PORT: u16 = 47_811;
/// L'instance de test (--dev) écoute à part, pour qu'on puisse lui demander de quitter.
const PORT_DEV: u16 = PORT + 1;
const MAGIC: &str = "DOTPLAYER/1";

// ───────────────────────── instance unique ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Play,
    Enqueue,
    Focus,
    /// fermer pour de bon l'instance ouverte (--quit, menu de la barre des tâches)
    Quit,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub mode: Mode,
    pub items: Vec<String>,
}

impl Request {
    pub fn from_args() -> Self {
        let mut mode = Mode::Play;
        let mut items = Vec::new();
        for a in std::env::args().skip(1) {
            match a.as_str() {
                "--quit" => return Self { mode: Mode::Quit, items: vec![] },
                "--enqueue" | "-e" => mode = Mode::Enqueue,
                _ if a.starts_with("--") => {}
                _ => items.push(a),
            }
        }
        if items.is_empty() {
            mode = Mode::Focus;
        }
        Self { mode, items }
    }
}

fn port(dev: bool) -> u16 {
    if dev { PORT_DEV } else { PORT }
}

pub fn bind(dev: bool) -> Option<TcpListener> {
    TcpListener::bind(("127.0.0.1", port(dev))).ok()
}

/// Envoie la requête à l'instance déjà ouverte.
pub fn send(req: &Request, dev: bool) -> io::Result<()> {
    let addr: SocketAddr = ([127, 0, 0, 1], port(dev)).into();
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(800))?;
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
            windows_sys::Win32::UI::WindowsAndMessaging::ASFW_ANY,
        );
    }
    let mode = match req.mode {
        Mode::Play => "play",
        Mode::Enqueue => "enqueue",
        Mode::Focus => "focus",
        Mode::Quit => "quit",
    };
    let mut msg = format!("{}\n{}\n", MAGIC, mode);
    for i in &req.items {
        msg.push_str(i);
        msg.push('\n');
    }
    s.write_all(msg.as_bytes())?;
    s.flush()
}

pub fn serve(listener: TcpListener, tx: Sender<Request>, ctx: egui::Context) {
    std::thread::Builder::new()
        .name("ipc".into())
        .spawn(move || {
            for conn in listener.incoming().flatten() {
                let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = String::new();
                let mut conn = conn;
                if conn.read_to_string(&mut buf).is_err() && buf.is_empty() {
                    continue;
                }
                let mut lines = buf.lines();
                if lines.next() != Some(MAGIC) {
                    continue;
                }
                let mode = match lines.next() {
                    Some("play") => Mode::Play,
                    Some("enqueue") => Mode::Enqueue,
                    Some("quit") => Mode::Quit,
                    _ => Mode::Focus,
                };
                let items = lines.filter(|l| !l.trim().is_empty()).map(String::from).collect();
                let _ = tx.send(Request { mode, items });
                ctx.request_repaint();
            }
        })
        .ok();
}

// ───────────────────────── menu clic droit ─────────────────────────

const VERBS: &[(&str, &str)] = &[
    (r"Software\Classes\Directory\shell", "%1"),
    (r"Software\Classes\Directory\Background\shell", "%V"),
    (r"Software\Classes\SystemFileAssociations\audio\shell", "%1"),
    (r"Software\Classes\Drive\shell", "%1"),
];

fn exe_path() -> io::Result<String> {
    Ok(std::env::current_exe()?.to_string_lossy().into_owned())
}

pub fn icon_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("dotplayer.ico")))
        .unwrap_or_else(|| PathBuf::from("dotplayer.ico"))
}

/// Le code de la langue de Windows, par exemple « fr-FR ».
pub fn langue() -> String {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    #[cfg(debug_assertions)]
    if let Ok(l) = std::env::var("DOTPLAYER_LANGUE") {
        return l;
    }
    let mut nom = [0u16; 85];
    // SAFETY : Windows écrit au plus `nom.len()` unités dans ce tableau.
    let n = unsafe { LCIDToLocaleName(GetUserDefaultUILanguage() as u32, nom.as_mut_ptr(), nom.len() as i32, 0) };
    String::from_utf16_lossy(&nom[..n.max(1) as usize - 1])
}

/// Installe les entrées. Renvoie un message pour l'utilisateur.
/// Le booléen dit si le menu de Windows 11 en fait partie.
pub fn register() -> io::Result<(String, bool)> {
    let exe = exe_path()?;
    let icon = icon_path();
    if !icon.exists() {
        // installé par le MSI dans Program Files (non inscriptible) ; sinon on l'écrit
        let _ = std::fs::write(&icon, make_ico());
    }
    let icon = icon.to_string_lossy().into_owned();
    let hk = RegKey::predef(HKEY_CURRENT_USER);

    // comme le menu de Windows 11, dont la DLL ne connaît pas le réglage de l'appli
    let l = Langue::du_systeme();
    for (base, arg) in VERBS {
        // « Ajouter à la file » a été retiré du menu : on efface celui des versions précédentes
        let _ = hk.delete_subkey_all(format!(r"{}\DotPlayer.Enqueue", base));
        let (k, _) = hk.create_subkey(format!(r"{}\DotPlayer.Play", base))?;
        k.set_value("", &langue::tr_en(l, "Lire avec Oto Player"))?;
        k.set_value("Icon", &icon)?;
        k.set_value("MultiSelectModel", &"Player")?;
        let (c, _) = k.create_subkey("command")?;
        c.set_value("", &format!("\"{}\" \"{}\"", exe, arg))?;
    }

    // « Ouvrir avec » pour les fichiers audio
    let (app, _) = hk.create_subkey(r"Software\Classes\Applications\dotplayer.exe")?;
    app.set_value("FriendlyAppName", &APP)?;
    let (ic, _) = app.create_subkey("DefaultIcon")?;
    ic.set_value("", &icon)?;
    let (cmd, _) = app.create_subkey(r"shell\open\command")?;
    cmd.set_value("", &format!("\"{}\" \"%1\"", exe))?;
    let (types, _) = app.create_subkey("SupportedTypes")?;
    for e in crate::library::AUDIO_EXT {
        types.set_value(format!(".{}", e), &"")?;
    }

    notify_shell();
    Ok(match register_modern() {
        Ok(()) => (tr("Menu clic droit installé (menu Windows 11 + « Afficher plus d'options »).").into(), true),
        Err(e) => (f!("Menu classique installé (« Afficher plus d'options »). Menu Windows 11 : {}", e), false),
    })
}

pub fn unregister() -> io::Result<()> {
    let _ = powershell(&remove_packages_cmd());
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    for (base, _) in VERBS {
        for key in ["DotPlayer.Play", "DotPlayer.Enqueue"] {
            let _ = hk.delete_subkey_all(format!(r"{}\{}", base, key));
        }
    }
    let _ = hk.delete_subkey_all(r"Software\Classes\Applications\dotplayer.exe");
    notify_shell();
    Ok(())
}

pub fn is_registered() -> bool {
    let hk = RegKey::predef(HKEY_CURRENT_USER);
    hk.open_subkey(r"Software\Classes\Directory\shell\DotPlayer.Play\command")
        .and_then(|k| k.get_value::<String, _>(""))
        .map(|v| exe_path().map(|e| v.contains(&e)).unwrap_or(false))
        .unwrap_or(false)
}

// ───────────────────── menu moderne de Windows 11 ─────────────────────
// Windows 11 n'affiche dans son menu principal que les commandes fournies par un
// gestionnaire COM IExplorerCommand appartenant à un paquet (MSIX). On déclare un
// paquet « sparse » pointant vers le dossier de l'exe, où se trouve la DLL
// dotplayer_shell.dll. Deux modes :
// - paquets .msix signés livrés par le MSI à côté de l'exe : Add-AppxPackage -Path
//   (le certificat a été approuvé par l'installateur, pas besoin du mode développeur) ;
// - sinon (version de développement) : manifestes non signés enregistrés avec
//   Add-AppxPackage -Register, ce qui exige le mode développeur.

const CLSID_PLAY: &str = "285928b6-cc16-4015-9123-b8cf6be44d7e";

fn powershell(cmd: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", cmd])
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| e.to_string())?;
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() && err.is_empty() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(err.lines().next().unwrap_or("échec PowerShell").to_string())
    }
}

/// Un paquet par action : Windows 11 regroupe en sous-menu les commandes d'un même paquet.
/// Il ne reste que « Lire avec Oto Player », qui apparaît donc directement dans le menu.
const PACKAGES: &[(&str, &str, &str, &[&str])] = &[("DotPlayer.ShellExt", "pkg-play", CLSID_PLAY, &["Directory", "Directory\\Background", "*"])];

/// Retire aussi le paquet « Ajouter à la file » des versions précédentes.
fn remove_packages_cmd() -> String {
    ["DotPlayer.ShellExt", "DotPlayer.ShellExt.Queue"].iter().map(|n| format!("Get-AppxPackage {} | Remove-AppxPackage; ", n)).collect()
}

/// Écrit, pour chaque paquet, `<dir>/<dossier>/AppxManifest.xml` et `logo.png`
/// (utilisé à l'enregistrement en développement et par le script de construction du MSI).
pub fn write_package_assets(dir: &std::path::Path) -> Result<(), String> {
    for (name, folder, clsid, types) in PACKAGES {
        let pdir = dir.join(folder);
        std::fs::create_dir_all(&pdir).map_err(|e| e.to_string())?;
        std::fs::write(pdir.join("logo.png"), make_png(150)).map_err(|e| e.to_string())?;
        let items: String = types
            .iter()
            .map(|t| format!("            <desktop5:ItemType Type=\"{}\">\n              <desktop5:Verb Id=\"DotPlayerVerb\" Clsid=\"{}\" />\n            </desktop5:ItemType>\n", t, clsid))
            .collect();
        let manifest = MANIFEST
            .replace("{NAME}", name)
            .replace("{CLSID}", clsid)
            .replace("{ITEMS}", &items)
            .replace("{VERSION}", &format!("{}.0", env!("CARGO_PKG_VERSION")));
        std::fs::write(pdir.join("AppxManifest.xml"), manifest).map_err(|e| e.to_string())?;
    }
    std::fs::write(dir.join("dotplayer.ico"), make_ico()).map_err(|e| e.to_string())?;
    Ok(())
}

fn register_modern() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("dossier de l'exe introuvable")?.to_path_buf();
    if !dir.join("dotplayer_shell.dll").exists() {
        return Err("dotplayer_shell.dll absente à côté de dotplayer.exe".into());
    }
    let q = |p: &std::path::Path| p.to_string_lossy().replace('\'', "''");
    let mut cmd = format!("$ErrorActionPreference='Stop'; {}", remove_packages_cmd());
    let signed = PACKAGES.iter().all(|p| dir.join(format!("{}.msix", p.1)).exists());
    if signed {
        for (_, folder, _, _) in PACKAGES {
            cmd.push_str(&format!("Add-AppxPackage -Path '{}' -ExternalLocation '{}'; ", q(&dir.join(format!("{}.msix", folder))), q(&dir)));
        }
    } else {
        let _ = std::fs::remove_file(dir.join("AppxManifest.xml")); // ancienne version (un seul paquet)
        write_package_assets(&dir)?;
        for (_, folder, _, _) in PACKAGES {
            cmd.push_str(&format!("Add-AppxPackage -Register '{}' -ExternalLocation '{}'; ", q(&dir.join(folder).join("AppxManifest.xml")), q(&dir)));
        }
    }
    powershell(&cmd).map(|_| ())
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Package
  xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
  xmlns:uap10="http://schemas.microsoft.com/appx/manifest/uap/windows10/10"
  xmlns:desktop4="http://schemas.microsoft.com/appx/manifest/desktop/windows10/4"
  xmlns:desktop5="http://schemas.microsoft.com/appx/manifest/desktop/windows10/5"
  xmlns:com="http://schemas.microsoft.com/appx/manifest/com/windows10"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap10 desktop4 desktop5 com rescap">
  <Identity Name="{NAME}" Publisher="CN=DotPlayer" Version="{VERSION}" ProcessorArchitecture="x64" />
  <Properties>
    <DisplayName>Oto Player</DisplayName>
    <PublisherDisplayName>Oto Player</PublisherDisplayName>
    <Logo>logo.png</Logo>
    <uap10:AllowExternalContent>true</uap10:AllowExternalContent>
  </Properties>
  <Resources>
    <Resource Language="fr-fr" />
  </Resources>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
    <rescap:Capability Name="unvirtualizedResources" />
  </Capabilities>
  <Applications>
    <Application Id="DotPlayer" Executable="dotplayer.exe" uap10:TrustLevel="mediumIL" uap10:RuntimeBehavior="win32App">
      <uap:VisualElements AppListEntry="none" DisplayName="Oto Player" Description="Lecteur de musique"
        BackgroundColor="transparent" Square150x150Logo="logo.png" Square44x44Logo="logo.png" />
      <Extensions>
        <desktop4:Extension Category="windows.fileExplorerContextMenus">
          <desktop4:FileExplorerContextMenus>
{ITEMS}          </desktop4:FileExplorerContextMenus>
        </desktop4:Extension>
        <com:Extension Category="windows.comServer">
          <com:ComServer>
            <com:SurrogateServer DisplayName="Oto Player">
              <com:Class Id="{CLSID}" Path="dotplayer_shell.dll" ThreadingModel="STA" />
            </com:SurrogateServer>
          </com:ComServer>
        </com:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>
"#;

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// PNG minimal (deflate « stocké », sans compression).
fn make_png(size: u32) -> Vec<u8> {
    let rgba = icon_rgba(size);
    let mut raw = Vec::with_capacity(rgba.len() + size as usize);
    for row in rgba.chunks((size * 4) as usize) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push((i + 1 == blocks.len()) as u8);
        z.extend_from_slice(&(b.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
        z.extend_from_slice(b);
    }
    let (mut a, mut bb) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        bb = (bb + a) % 65521;
    }
    z.extend_from_slice(&((bb << 16) | a).to_be_bytes());

    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |t: &[u8; 4], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let mut td = t.to_vec();
        td.extend_from_slice(d);
        out.extend_from_slice(&td);
        out.extend_from_slice(&crc32(&td).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

fn notify_shell() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
}

pub use crate::icon::{icon_rgba, make_ico};

// ───────────────────────── contrôles média système ─────────────────────────

pub use souvlaki::MediaControlEvent;
use souvlaki::{MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig};

pub struct Media {
    controls: MediaControls,
}

impl Media {
    pub fn new(hwnd: *mut std::ffi::c_void, tx: Sender<MediaControlEvent>, ctx: egui::Context) -> Option<Self> {
        let cfg = PlatformConfig { dbus_name: "dotplayer", display_name: APP, hwnd: Some(hwnd) };
        let mut controls = MediaControls::new(cfg).ok()?;
        controls
            .attach(move |e| {
                let _ = tx.send(e);
                ctx.request_repaint();
            })
            .ok()?;
        Some(Self { controls })
    }

    pub fn metadata(&mut self, title: &str, artist: &str, album: &str, duration: Option<Duration>) {
        let _ = self.controls.set_metadata(MediaMetadata {
            title: Some(title),
            artist: Some(artist).filter(|a| !a.is_empty()),
            album: Some(album).filter(|a| !a.is_empty()),
            cover_url: None,
            duration,
        });
    }

    pub fn playback(&mut self, state: crate::player::State, pos: Duration) {
        use crate::player::State;
        let p = Some(MediaPosition(pos));
        let pb = match state {
            State::Playing | State::Loading => MediaPlayback::Playing { progress: p },
            State::Paused => MediaPlayback::Paused { progress: p },
            State::Stopped => MediaPlayback::Stopped,
        };
        let _ = self.controls.set_playback(pb);
    }
}
