//! Mise à jour en un clic : chercher la dernière version publiée, vérifier la signature de son MSI, l'installer.
//!
//! Le programme ouvert ne peut pas se remplacer lui-même. Il lance une copie de lui, qui attend sa fermeture,
//! revérifie le fichier, lance Windows Installer, puis rouvre Oto Player.

use crate::langue::tr;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const VERSIONS: &str = "https://api.github.com/repos/robotetdragon/dotplayer/releases/latest";
const FICHIERS: &str = "https://github.com/robotetdragon/dotplayer/releases/download/";
/// Le certificat public d'Oto Player : seul un MSI signé par lui est installé.
const CERTIFICAT: &[u8] = include_bytes!("../packaging/dotplayer-public.der");
const COPIE: &str = "--mise-a-jour";
pub const FAITE: &str = "--a-jour";
pub const RATEE: &str = "--maj-ratee";

#[derive(Clone, Debug, PartialEq)]
pub struct Neuve {
    /// « 0.3.1 », sans le « v ».
    pub version: String,
    lien: String,
}

/// Dans les versions de développement, la variable d'essai ; rien dans les versions publiées.
fn essai(nom: &str) -> Option<String> {
    if cfg!(debug_assertions) { std::env::var(nom).ok() } else { None }
}

/// Une version de développement ne cherche rien, sauf pendant un essai.
fn adresse() -> Option<String> {
    if cfg!(debug_assertions) { essai("DOTPLAYER_VERSIONS") } else { Some(VERSIONS.into()) }
}

/// Le MSI ne remplace que le programme qu'il a installé, dans Program Files.
pub fn possible() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let installe = std::env::var_os("ProgramFiles").is_some_and(|d| !d.is_empty() && exe.starts_with(d));
    adresse().is_some() && (installe || essai("DOTPLAYER_VERSIONS").is_some())
}

fn numeros(v: &str) -> Option<[u32; 3]> {
    let mut n = v.split('.').map(|x| x.parse().ok());
    let r = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(r)
}

fn choisit(json: &[u8], actuelle: &str, debut: &str) -> Option<Neuve> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    let version = v["tag_name"].as_str()?.strip_prefix('v')?.to_string();
    if numeros(&version)? <= numeros(actuelle)? {
        return None;
    }
    let nom = format!("DotPlayer-{version}.msi");
    let lien = v["assets"].as_array()?.iter().find(|a| a["name"] == nom.as_str())?["browser_download_url"].as_str()?.to_string();
    lien.starts_with(debut).then_some(Neuve { version, lien })
}

/// Une seule requête, sans compte. Une panne ne dérange personne : on cherchera au prochain démarrage.
pub fn cherche() -> Option<Neuve> {
    let out = curl(&adresse()?, 4 * 1024 * 1024, 60)?.output().ok()?;
    let debut = essai("DOTPLAYER_VERSIONS").map_or(FICHIERS.to_string(), |_| "http://127.0.0.1:".into());
    out.status.success().then(|| choisit(&out.stdout, env!("CARGO_PKG_VERSION"), &debut))?
}

fn systeme(nom: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("SystemRoot")?).join("System32").join(nom))
}

/// Windows fournit curl depuis 2018 : pas besoin d'ajouter un client réseau à l'appli.
fn curl(url: &str, taille: u64, secondes: u32) -> Option<Command> {
    let permis = if essai("DOTPLAYER_VERSIONS").is_some() { "=http,https" } else { "=https" };
    let mut c = Command::new(systeme("curl.exe")?);
    // -q en premier : ignorer un éventuel .curlrc
    c.args(["-q", "--silent", "--fail", "--location", "--proto", permis, "--proto-redir", permis]);
    c.args(["--max-filesize", &taille.to_string(), "--max-time", &secondes.to_string()]);
    c.args(["--user-agent", concat!("DotPlayer/", env!("CARGO_PKG_VERSION")), "--url", url]);
    c.creation_flags(crate::youtube::CREATE_NO_WINDOW).stdin(Stdio::null());
    Some(c)
}

fn dossier() -> PathBuf {
    std::env::temp_dir().join("dotplayer-maj")
}

/// Retire ce qu'une mise à jour précédente a laissé.
pub fn menage() {
    // la copie vient peut-être de rouvrir Oto Player et finit de se fermer
    for _ in 0..5 {
        if !dossier().exists() || std::fs::remove_dir_all(dossier()).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

pub fn telecharge(n: &Neuve) -> Result<PathBuf, String> {
    let rate = || tr("LE TÉLÉCHARGEMENT A ÉCHOUÉ").to_string();
    std::fs::create_dir_all(dossier()).map_err(|_| rate())?;
    let msi = dossier().join(format!("DotPlayer-{}.msi", n.version));
    let fini = curl(&n.lien, 200 * 1024 * 1024, 900).and_then(|mut c| c.arg("--output").arg(&msi).status().ok());
    if !fini.is_some_and(|s| s.success()) {
        return Err(rate());
    }
    let f = ouvre(&msi).ok_or_else(rate)?;
    signature_valable(&f, &msi).then_some(()).ok_or_else(|| tr("FICHIER REFUSÉ : SIGNATURE INCORRECTE").to_string())?;
    Ok(msi)
}

/// Lance la copie qui fera le remplacement. Elle attend que ce programme se ferme :
/// l'entrée qu'on lui donne reste ouverte jusque-là.
pub fn lance(msi: &Path) -> Result<Child, String> {
    let copie = dossier().join("DotPlayer-maj.exe");
    let lance = || -> std::io::Result<Child> {
        let exe = std::env::current_exe()?;
        std::fs::copy(&exe, &copie)?;
        Command::new(&copie).arg(COPIE).arg(msi).arg(exe).current_dir(dossier()).stdin(Stdio::piped()).spawn()
    };
    lance().map_err(|_| tr("LA MISE À JOUR N'A PAS PU DÉMARRER").into())
}

/// Le travail de la copie. `false` si le programme n'a pas été lancé pour ça.
pub fn remplace_si_demande() -> bool {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    if a.first().map_or(true, |x| x != COPIE) {
        return false;
    }
    let [_, msi, exe] = a.as_slice() else { return true };
    let _ = std::io::stdin().read_to_end(&mut vec![]);
    std::thread::sleep(Duration::from_millis(400));
    let exe = Path::new(exe);
    let mot = if installe(Path::new(msi)).is_some() { FAITE } else { RATEE };
    let mut c = Command::new(exe);
    if essai("DOTPLAYER_VERSIONS").is_some() {
        c.arg("--dev");
    }
    let _ = c.arg(mot).current_dir(exe.parent().unwrap_or(exe)).stdin(Stdio::null()).spawn();
    true
}

/// Windows Installer refuse lui-même de revenir à une version plus ancienne.
fn installe(msi: &Path) -> Option<()> {
    // le fichier reste verrouillé jusqu'au bout : personne ne peut l'échanger après la vérification
    let f = ouvre(msi)?;
    if !signature_valable(&f, msi) {
        return None;
    }
    let outil = essai("DOTPLAYER_MSIEXEC").map(PathBuf::from).or_else(|| systeme("msiexec.exe"))?;
    let fin = Command::new(outil).arg("/i").arg(msi).args(["/passive", "/norestart"]).status().ok()?;
    // 3010 : installé, Windows aimerait redémarrer
    matches!(fin.code(), Some(0 | 3010)).then_some(())
}

/// Ouvert en lecture, et interdit aux autres d'écrire tant qu'il l'est.
fn ouvre(f: &Path) -> Option<File> {
    const LECTURE_SEULE: u32 = 1;
    File::options().read(true).share_mode(LECTURE_SEULE).open(f).ok()
}

/// Vrai si Windows juge le fichier intact et si son signataire est exactement notre certificat.
fn signature_valable(f: &File, chemin: &Path) -> bool {
    use windows_sys::Win32::Foundation::CERT_E_UNTRUSTEDROOT;
    use windows_sys::Win32::Security::WinTrust::*;
    let large: Vec<u16> = OsStr::new(chemin).encode_wide().chain(Some(0)).collect();
    // SAFETY : ces structures de Windows sont faites d'entiers et de pointeurs, zéro y est valable ;
    // `large`, `f` et `fichier` vivent jusqu'au dernier appel ; les pointeurs rendus par Windows
    // sont testés, et lus avant que l'état ne soit libéré par WTD_STATEACTION_CLOSE.
    unsafe {
        let mut fichier: WINTRUST_FILE_INFO = std::mem::zeroed();
        fichier.cbStruct = std::mem::size_of::<WINTRUST_FILE_INFO>() as u32;
        fichier.pcwszFilePath = large.as_ptr();
        fichier.hFile = f.as_raw_handle() as _;
        let mut d: WINTRUST_DATA = std::mem::zeroed();
        d.cbStruct = std::mem::size_of::<WINTRUST_DATA>() as u32;
        d.dwUIChoice = WTD_UI_NONE;
        d.fdwRevocationChecks = WTD_REVOKE_NONE;
        d.dwUnionChoice = WTD_CHOICE_FILE;
        d.Anonymous.pFile = &mut fichier;
        d.dwStateAction = WTD_STATEACTION_VERIFY;
        d.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL;
        let mut regle = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let sans_fenetre = -1isize as _;
        let verdict = WinVerifyTrust(sans_fenetre, &mut regle, &mut d as *mut _ as _);
        let etat = WTHelperProvDataFromStateData(d.hWVTStateData);
        let signataire = if etat.is_null() { std::ptr::null_mut() } else { WTHelperGetProvSignerFromChain(etat, 0, 0, 0) };
        let certificat = if signataire.is_null() { std::ptr::null_mut() } else { WTHelperGetProvCertFromChain(signataire, 0) };
        let le_notre = !certificat.is_null() && !(*certificat).pCert.is_null() && {
            let c = &*(*certificat).pCert;
            std::slice::from_raw_parts(c.pbCertEncoded, c.cbCertEncoded as usize) == CERTIFICAT
        };
        d.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(sans_fenetre, &mut regle, &mut d as *mut _ as _);
        // notre certificat est signé par lui-même : aucune autorité ne le garantit, c'est attendu
        (verdict == 0 || verdict == CERT_E_UNTRUSTEDROOT) && le_notre
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_a_proposer() {
        let annonce = |tag: &str, nom: &str, lien: &str| serde_json::to_vec(&serde_json::json!({"tag_name": tag, "assets": [{"name": nom, "browser_download_url": lien}]})).unwrap();
        let bon = format!("{FICHIERS}v0.3.10/DotPlayer-0.3.10.msi");
        let n = choisit(&annonce("v0.3.10", "DotPlayer-0.3.10.msi", &bon), "0.3.9", FICHIERS).unwrap();
        assert_eq!((n.version.as_str(), n.lien), ("0.3.10", bon.clone()));
        assert_eq!(choisit(&annonce("v0.3.10", "DotPlayer-0.3.10.msi", &bon), "0.3.10", FICHIERS), None);
        assert_eq!(choisit(&annonce("v0.3.10", "DotPlayer-0.3.10.msi", &bon), "0.4.0", FICHIERS), None);
        assert_eq!(choisit(&annonce("v0.3.10", "autre.msi", &bon), "0.3.9", FICHIERS), None);
        assert_eq!(choisit(&annonce("v0.3.10", "DotPlayer-0.3.10.msi", "https://ailleurs.example/x.msi"), "0.3.9", FICHIERS), None);
        assert_eq!(choisit(b"{}", "0.3.9", FICHIERS), None);
    }

    fn juge(p: &Path) -> bool {
        signature_valable(&ouvre(p).unwrap(), p)
    }

    /// Demande un MSI construit et signé : `DOTPLAYER_MSI=dist/DotPlayer-x.msi cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn signature_du_msi() {
        let msi = PathBuf::from(std::env::var_os("DOTPLAYER_MSI").unwrap());
        assert!(juge(&msi));
        let mut o = std::fs::read(&msi).unwrap();
        let milieu = o.len() / 2;
        o[milieu] ^= 1;
        let abime = std::env::temp_dir().join(format!("dotplayer-abime-{}.msi", std::process::id()));
        std::fs::write(&abime, o).unwrap();
        assert!(!juge(&abime));
        std::fs::write(&abime, b"rien").unwrap();
        assert!(!juge(&abime));
        std::fs::remove_file(abime).unwrap();
        // signé, mais par quelqu'un d'autre
        assert!(!juge(&systeme("curl.exe").unwrap()));
    }
}
