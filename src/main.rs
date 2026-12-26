#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(unknown_lints, float_literal_f32_fallback)]

mod app;
mod decoder;
mod dotmatrix;
#[cfg(debug_assertions)]
mod essai;
mod hotkeys;
mod icon;
mod langue;
mod pipe_stream;
mod library;
mod liste;
mod maj;
mod os;
mod player;
mod son;
mod taskbar;
mod textes;
mod theme;
mod youtube;

fn message(title: &str, text: &str) {
    rfd::MessageDialog::new().set_title(title).set_description(text).set_buttons(rfd::MessageButtons::Ok).show();
}

fn main() -> eframe::Result<()> {
    if maj::remplace_si_demande() {
        return Ok(());
    }
    // avant la lecture des réglages, et pour l'installateur : la langue de Windows
    langue::choisit(None);
    let args: Vec<String> = std::env::args().collect();
    // --quiet : sans fenêtre de message (installateur MSI) ; le résultat va dans
    // %TEMP%\dotplayer-install.log et dans le code de sortie.
    let quiet = args.iter().any(|a| a == "--quiet");
    let report = |text: &str, ok: bool| {
        if quiet {
            let _ = std::fs::write(std::env::temp_dir().join("dotplayer-install.log"), text);
            if !ok {
                std::process::exit(2);
            }
        } else {
            message(os::APP, text);
        }
    };
    if args.iter().any(|a| a == "--register") {
        match os::register() {
            Ok((m, complet)) => report(&m, complet),
            Err(e) => report(&f!("Échec : {}", e), false),
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--unregister") {
        let _ = os::unregister();
        report(langue::tr("Menu clic droit retiré."), true);
        return Ok(());
    }
    if let Some(i) = args.iter().position(|a| a == "--package-assets") {
        // construction du MSI : manifestes des paquets, logos et icône dans <dossier>
        let dir = std::path::PathBuf::from(args.get(i + 1).map(String::as_str).unwrap_or("."));
        if let Err(e) = os::write_package_assets(&dir) {
            eprintln!("{}", e);
            std::process::exit(1);
        }
        return Ok(());
    }

    if let Some(i) = args.iter().position(|a| a == "--probe") {
        // Diagnostic : dotplayer --probe <id YouTube | fichier>
        player::probe(args.get(i + 1).map(String::as_str).unwrap_or(""));
        return Ok(());
    }

    let req = os::Request::from_args();
    // --dev : instance de test, indépendante (pas d'instance unique, sauvegarde séparée)
    let dev = args.iter().any(|a| a == "--dev");
    if req.mode == os::Mode::Quit {
        // rien d'ouvert : rien à fermer
        let _ = os::send(&req, dev);
        return Ok(());
    }
    let listener = os::bind(dev);
    if listener.is_none() && !dev && os::send(&req, dev).is_ok() {
        // une instance tourne déjà : elle a reçu les fichiers
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(os::APP)
            .with_app_id(if dev { "dotplayer-dev" } else { "dotplayer" })
            .with_inner_size([440.0, 780.0])
            .with_min_inner_size([360.0, 560.0])
            .with_decorations(false)
            .with_resizable(true)
            .with_drag_and_drop(true),
        // position et taille gérées par l'appli : eframe enregistrerait aussi la
        // géométrie d'une fenêtre réduite (zone de notification) et la rouvrirait minuscule
        persist_window: false,
        ..Default::default()
    };
    let name = if dev { "DotPlayer-dev" } else { os::DONNEES };
    eframe::run_native(name, options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, req, listener)))))
}
