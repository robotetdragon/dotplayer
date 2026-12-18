//! Intègre l'icône (.ico multi-tailles) dans l'exe comme ressource Windows n°1.
//! Nécessite windres (MinGW). Sans windres, la compilation continue sans icône.

#[path = "src/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ico = out.join("dotplayer.ico");
    std::fs::write(&ico, icon::make_ico()).unwrap();
    let rc = out.join("dotplayer.rc");
    std::fs::write(&rc, format!("1 ICON \"{}\"\n", ico.to_string_lossy().replace('\\', "/"))).unwrap();
    let obj = out.join("dotplayer_res.o");
    let ok = std::process::Command::new("windres")
        .arg("-i")
        .arg(&rc)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&obj)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok {
        println!("cargo:rustc-link-arg-bins={}", obj.display());
    } else {
        println!("cargo:warning=windres introuvable : exe compilé sans icône");
    }
}
