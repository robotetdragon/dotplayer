//! Raccourcis clavier globaux (actifs même quand Oto Player n'a pas le focus),
//! via RegisterHotKey. Les messages WM_HOTKEY arrivent dans la procédure de fenêtre
//! sous-classée de taskbar.rs.

use crate::langue::tr;
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
};

/// Premier identifiant passé à RegisterHotKey (identifiant = BASE_ID + n° d'action).
pub const BASE_ID: i32 = 0x0D10;

/// Actions disponibles (à traduire à l'affichage), dans l'ordre des identifiants.
pub const ACTIONS: [&str; 7] = ["Lecture / pause", "Suivant", "Précédent", "Volume +", "Volume −", "Mini-lecteur", "Afficher / cacher"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// nom egui de la touche (`egui::Key::name`)
    pub key: String,
}

impl Combo {
    fn new(key: egui::Key) -> Self {
        Self { ctrl: true, alt: true, shift: false, key: key.name().to_string() }
    }

    /// Combinaison saisie, si elle est utilisable comme raccourci global
    /// (au moins Ctrl ou Alt, et une touche que Windows sait enregistrer).
    pub fn capture(key: egui::Key, m: egui::Modifiers) -> Option<Self> {
        let c = Self { ctrl: m.ctrl, alt: m.alt, shift: m.shift, key: key.name().to_string() };
        ((c.ctrl || c.alt) && c.vk().is_some()).then_some(c)
    }

    pub fn label(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str(tr("CTRL "));
        }
        if self.alt {
            s.push_str("ALT ");
        }
        if self.shift {
            s.push_str(tr("MAJ "));
        }
        let k = match self.key.as_str() {
            "Left" | "ArrowLeft" => "←",
            "Right" | "ArrowRight" => "→",
            "Up" | "ArrowUp" => "↑",
            "Down" | "ArrowDown" => "↓",
            "Space" => tr("ESPACE"),
            other => other,
        };
        s.push_str(&k.to_uppercase());
        s
    }

    fn vk(&self) -> Option<u32> {
        vk(egui::Key::from_name(&self.key)?)
    }

    fn mods(&self) -> HOT_KEY_MODIFIERS {
        let mut m = MOD_NOREPEAT;
        if self.ctrl {
            m |= MOD_CONTROL;
        }
        if self.alt {
            m |= MOD_ALT;
        }
        if self.shift {
            m |= MOD_SHIFT;
        }
        m
    }
}

/// Code de touche virtuelle Windows d'une touche egui.
fn vk(k: egui::Key) -> Option<u32> {
    use egui::Key::*;
    Some(match k {
        ArrowLeft => 0x25,
        ArrowUp => 0x26,
        ArrowRight => 0x27,
        ArrowDown => 0x28,
        Space => 0x20,
        PageUp => 0x21,
        PageDown => 0x22,
        End => 0x23,
        Home => 0x24,
        Insert => 0x2D,
        Delete => 0x2E,
        _ => {
            let n = k.name();
            let c = n.chars().next()?;
            if n.len() == 1 && (c.is_ascii_uppercase() || c.is_ascii_digit()) {
                c as u32
            } else if let Some(f) = n.strip_prefix('F').and_then(|x| x.parse::<u32>().ok()).filter(|f| (1..=24).contains(f)) {
                0x6F + f
            } else {
                return None;
            }
        }
    })
}

pub fn defaults() -> Vec<Option<Combo>> {
    use egui::Key::*;
    [Space, ArrowRight, ArrowLeft, ArrowUp, ArrowDown, M, P].into_iter().map(|k| Some(Combo::new(k))).collect()
}

/// Raccourcis enregistrés auprès de Windows pour une fenêtre.
pub struct Hotkeys {
    hwnd: isize,
    registered: Vec<bool>,
}

impl Hotkeys {
    pub fn new(hwnd: isize) -> Self {
        Self { hwnd, registered: Vec::new() }
    }

    /// (Ré)enregistre tous les raccourcis. Renvoie, pour chacun, s'il est actif
    /// (false : combinaison déjà prise par un autre programme, ou vide).
    pub fn apply(&mut self, combos: &[Option<Combo>]) -> Vec<bool> {
        self.clear();
        let hwnd = HWND(self.hwnd as *mut _);
        self.registered = combos
            .iter()
            .enumerate()
            .map(|(i, c)| match c.as_ref().and_then(|c| c.vk().map(|v| (c.mods(), v))) {
                Some((m, v)) => unsafe { RegisterHotKey(hwnd, BASE_ID + i as i32, m, v).is_ok() },
                None => false,
            })
            .collect();
        self.registered.clone()
    }

    pub fn clear(&mut self) {
        let hwnd = HWND(self.hwnd as *mut _);
        for (i, on) in self.registered.iter().enumerate() {
            if *on {
                unsafe {
                    let _ = UnregisterHotKey(hwnd, BASE_ID + i as i32);
                }
            }
        }
        self.registered.clear();
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.clear();
    }
}
