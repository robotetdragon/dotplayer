//! Boutons précédent / lecture-pause / suivant sous la miniature de la barre des tâches
//! (ITaskbarList3::ThumbBarAddButtons). Les clics arrivent en WM_COMMAND sur la
//! fenêtre : on la sous-classe pour les intercepter sans toucher à winit.

use crate::langue::tr;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, SetWindowSubclass, TaskbarList, THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, RegisterWindowMessageW, HICON, ICONINFO, WM_COMMAND};

#[derive(Clone, Copy, Debug)]
pub enum ThumbCmd {
    Prev,
    Toggle,
    Next,
    /// clic sur l'icône de notification : afficher / cacher la fenêtre
    ToggleWindow,
    /// raccourci global n° (voir hotkeys::ACTIONS)
    Hotkey(usize),
    Show,
    Quit,
}

static SINK: Mutex<Option<(Sender<ThumbCmd>, egui::Context)>> = Mutex::new(None);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static RECREATE: AtomicBool = AtomicBool::new(false);
static TRAY_CREATED: AtomicU32 = AtomicU32::new(0);
static RECREATE_TRAY: AtomicBool = AtomicBool::new(false);
/// Titre et état affichés en tête du menu de l'icône de notification.
static TRAY_INFO: Mutex<(String, bool)> = Mutex::new((String::new(), false));
const TRAY_MSG: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 0x51;

fn emit(c: ThumbCmd) {
    if let Ok(g) = SINK.lock() {
        if let Some((tx, ctx)) = g.as_ref() {
            let _ = tx.send(c);
            ctx.request_repaint();
        }
    }
}

unsafe fn tray_menu(hwnd: HWND) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::*;
    let Ok(menu) = CreatePopupMenu() else { return };
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (title, playing) = TRAY_INFO.lock().map(|g| g.clone()).unwrap_or_default();
    let items: [(u32, MENU_ITEM_FLAGS, String); 8] = [
        (0, MF_STRING | MF_GRAYED, if title.is_empty() { "Oto Player".into() } else { title.chars().take(60).collect() }),
        (0, MF_SEPARATOR, String::new()),
        (2, MF_STRING, if playing { tr("Pause").into() } else { tr("Lecture").into() }),
        (3, MF_STRING, tr("Suivant").into()),
        (1, MF_STRING, tr("Précédent").into()),
        (0, MF_SEPARATOR, String::new()),
        (4, MF_STRING, tr("Afficher Oto Player").into()),
        (5, MF_STRING, tr("Quitter").into()),
    ];
    for (id, flags, text) in &items {
        let w = wide(text);
        let _ = AppendMenuW(menu, *flags, *id as usize, windows::core::PCWSTR(w.as_ptr()));
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    match cmd.0 {
        1 => emit(ThumbCmd::Prev),
        2 => emit(ThumbCmd::Toggle),
        3 => emit(ThumbCmd::Next),
        4 => emit(ThumbCmd::Show),
        5 => emit(ThumbCmd::Quit),
        _ => {}
    }
}

unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if msg == WM_COMMAND && ((wp.0 >> 16) & 0xFFFF) as u32 == THBN_CLICKED {
        let cmd = match wp.0 & 0xFFFF {
            1 => Some(ThumbCmd::Prev),
            2 => Some(ThumbCmd::Toggle),
            3 => Some(ThumbCmd::Next),
            _ => None,
        };
        if let Some(c) = cmd {
            emit(c);
        }
        return LRESULT(0);
    }
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY {
        let id = wp.0 as i32 - crate::hotkeys::BASE_ID;
        if (0..crate::hotkeys::ACTIONS.len() as i32).contains(&id) {
            emit(ThumbCmd::Hotkey(id as usize));
            return LRESULT(0);
        }
    }
    if msg == TRAY_MSG {
        use windows::Win32::UI::WindowsAndMessaging::{WM_LBUTTONUP, WM_RBUTTONUP};
        match (lp.0 as u32) & 0xFFFF {
            WM_LBUTTONUP => emit(ThumbCmd::ToggleWindow),
            WM_RBUTTONUP => tray_menu(hwnd),
            _ => {}
        }
        return LRESULT(0);
    }
    let tc = TRAY_CREATED.load(Ordering::Relaxed);
    if tc != 0 && msg == tc {
        // l'Explorateur a redémarré : l'icône de notification est à recréer
        RECREATE_TRAY.store(true, Ordering::Relaxed);
        emit_repaint();
    }
    let tbc = TASKBAR_CREATED.load(Ordering::Relaxed);
    if tbc != 0 && msg == tbc {
        // l'Explorateur a (re)créé le bouton de la barre des tâches
        RECREATE.store(true, Ordering::Relaxed);
        if let Ok(g) = SINK.lock() {
            if let Some((_, ctx)) = g.as_ref() {
                ctx.request_repaint();
            }
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

fn emit_repaint() {
    if let Ok(g) = SINK.lock() {
        if let Some((_, ctx)) = g.as_ref() {
            ctx.request_repaint();
        }
    }
}

/// Ajoute « Quitter Oto Player » au clic droit de l'icône dans la barre des tâches : « Fermer la
/// fenêtre », que Windows y met, range seulement Oto Player dans la zone de notification.
/// L'entrée relance l'exe avec --quit, qui prévient l'instance ouverte. Sur un fil à part :
/// Windows écrit la liste sur le disque.
pub fn menu_de_la_barre() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    let titre = tr("Quitter Oto Player");
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() {
            if let Err(e) = ecrit_menu(titre) {
                eprintln!("menu de la barre des tâches : {e}");
            }
            CoUninitialize();
        }
    });
}

unsafe fn ecrit_menu(titre: &str) -> windows::core::Result<()> {
    use windows::core::{Interface, HSTRING, PROPVARIANT};
    use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
    use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink};
    let Ok(exe) = std::env::current_exe() else { return Ok(()) };
    let exe = HSTRING::from(exe.as_os_str());
    let lien: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    lien.SetPath(&exe)?;
    lien.SetArguments(if std::env::args().any(|a| a == "--dev") { w!("--dev --quit") } else { w!("--quit") })?;
    lien.SetIconLocation(&exe, 0)?;
    let proprietes: IPropertyStore = lien.cast()?;
    proprietes.SetValue(&PKEY_Title, &PROPVARIANT::from(titre))?;
    proprietes.Commit()?;
    let taches: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
    taches.AddObject(&lien)?;
    let liste: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
    let mut places = 0;
    let _retires: IObjectArray = liste.BeginList(&mut places)?;
    liste.AddUserTasks(&taches.cast::<IObjectArray>()?)?;
    liste.CommitList()
}

/// Applique l'icône intégrée à l'exe (ressource 1) à la fenêtre, en grand et petit
/// format. L'icône passée par winit a un masque de transparence erroné (coins noirs).
pub fn set_window_icon(hwnd: isize) {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, WM_SETICON,
    };
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return };
        let hwnd = HWND(hwnd as *mut _);
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let size = GetSystemMetrics(metric);
            if let Ok(h) = LoadImageW(module, windows::core::PCWSTR(1 as *const u16), IMAGE_ICON, size, size, LR_DEFAULTCOLOR) {
                SendMessageW(hwnd, WM_SETICON, WPARAM(kind as usize), LPARAM(h.0 as isize));
            }
        }
    }
}

/// Coins arrondis de Windows 11 pour la fenêtre sans bordure (sans effet sur Windows 10).
pub fn set_round_corners(hwnd: isize) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
    unsafe {
        let pref = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as *mut _),
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            std::mem::size_of_val(&pref) as u32,
        );
    }
}

impl Drop for Thumb {
    fn drop(&mut self) {
        use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIM_DELETE};
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.nid());
        }
    }
}

pub struct Thumb {
    list: ITaskbarList3,
    hwnd: HWND,
    icons: [HICON; 4], // prev, play, pause, next
    added: bool,
    shown_playing: Option<bool>,
    attempts: u32,
    tray: bool,
    tray_icon: HICON,
    tray_tip: String,
    /// bouton présent dans la barre des tâches
    tab: bool,
}

fn light_theme() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .map(|v| v != 0)
        .unwrap_or(true)
}

/// Rastérise une icône 32×32 (suréchantillonnage 4×) : 0 prev, 1 play, 2 pause, 3 next.
fn icon(kind: usize, rgb: [u8; 3]) -> HICON {
    const N: usize = 32;
    let tri = |p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        let s = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1);
        let (d1, d2, d3) = (s(p, a, b), s(p, b, c), s(p, c, a));
        !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
    };
    let rect = |p: (f32, f32), x0: f32, x1: f32| p.0 >= x0 && p.0 <= x1 && p.1 >= 0.27 && p.1 <= 0.73;
    let inside = |p: (f32, f32)| match kind {
        0 => rect(p, 0.25, 0.33) || tri(p, (0.73, 0.27), (0.73, 0.73), (0.35, 0.5)),
        1 => tri(p, (0.33, 0.24), (0.33, 0.76), (0.78, 0.5)),
        2 => rect(p, 0.29, 0.42) || rect(p, 0.58, 0.71),
        _ => rect(p, 0.67, 0.75) || tri(p, (0.27, 0.27), (0.27, 0.73), (0.65, 0.5)),
    };
    let mut bgra = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let mut hits = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let p = ((x as f32 + (sx as f32 + 0.5) / 4.0) / N as f32, (y as f32 + (sy as f32 + 0.5) / 4.0) / N as f32);
                    hits += inside(p) as u32;
                }
            }
            let a = hits * 255 / 16;
            let i = (y * N + x) * 4;
            bgra[i] = rgb[2];
            bgra[i + 1] = rgb[1];
            bgra[i + 2] = rgb[0];
            bgra[i + 3] = a as u8;
        }
    }
    let mask = vec![0u8; N * N / 8];
    unsafe {
        let color = CreateBitmap(N as i32, N as i32, 1, 32, Some(bgra.as_ptr() as *const _));
        let mbmp = CreateBitmap(N as i32, N as i32, 1, 1, Some(mask.as_ptr() as *const _));
        let ii = ICONINFO { fIcon: BOOL(1), xHotspot: 0, yHotspot: 0, hbmMask: mbmp, hbmColor: color };
        let h = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(color);
        let _ = DeleteObject(mbmp);
        h
    }
}

fn tip(s: &str) -> [u16; 260] {
    let mut t = [0u16; 260];
    for (i, c) in s.encode_utf16().take(259).enumerate() {
        t[i] = c;
    }
    t
}

impl Thumb {
    pub fn new(hwnd: isize, tx: Sender<ThumbCmd>, ctx: egui::Context) -> Option<Self> {
        let hwnd = HWND(hwnd as *mut _);
        unsafe {
            let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok()?;
            list.HrInit().ok()?;
            *SINK.lock().ok()? = Some((tx, ctx));
            TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarButtonCreated")), Ordering::Relaxed);
            TRAY_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
            if !SetWindowSubclass(hwnd, Some(subclass), 0xD07, 0).as_bool() {
                return None;
            }
            let rgb = if light_theme() { [0x1A, 0x1A, 0x1A] } else { [0xF4, 0xF4, 0xF4] };
            let icons = [icon(0, rgb), icon(1, rgb), icon(2, rgb), icon(3, rgb)];
            let mut t = Self { list, hwnd, icons, added: false, shown_playing: None, attempts: 0, tray: false, tray_icon: Self::small_icon(), tray_tip: String::new(), tab: true };
            t.tray_add();
            Some(t)
        }
    }

    fn buttons(&self, playing: bool) -> [THUMBBUTTON; 3] {
        let b = |id: u32, icon: HICON, t: &str| THUMBBUTTON {
            dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
            iId: id,
            iBitmap: 0,
            hIcon: icon,
            szTip: tip(t),
            dwFlags: THBF_ENABLED,
        };
        [
            b(1, self.icons[0], tr("Précédent")),
            if playing { b(2, self.icons[2], tr("Pause")) } else { b(2, self.icons[1], tr("Lecture")) },
            b(3, self.icons[3], tr("Suivant")),
        ]
    }

    fn small_icon() -> HICON {
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, LoadImageW, IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXSMICON};
        unsafe {
            let Ok(m) = GetModuleHandleW(None) else { return HICON::default() };
            let s = GetSystemMetrics(SM_CXSMICON);
            LoadImageW(m, windows::core::PCWSTR(1 as *const u16), IMAGE_ICON, s, s, LR_DEFAULTCOLOR).map(|h| HICON(h.0)).unwrap_or_default()
        }
    }

    fn nid(&self) -> windows::Win32::UI::Shell::NOTIFYICONDATAW {
        use windows::Win32::UI::Shell::*;
        let mut n = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY_MSG,
            hIcon: self.tray_icon,
            ..Default::default()
        };
        let tip = if self.tray_tip.is_empty() { "Oto Player".to_string() } else { self.tray_tip.clone() };
        for (i, c) in tip.encode_utf16().take(127).enumerate() {
            n.szTip[i] = c;
        }
        n
    }

    fn tray_add(&mut self) {
        use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIM_ADD};
        self.tray = unsafe { Shell_NotifyIconW(NIM_ADD, &self.nid()).as_bool() };
    }

    /// Infobulle et menu de l'icône de notification.
    pub fn set_tray_info(&mut self, title: &str, artist: &str, playing: bool) {
        use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIM_MODIFY};
        if let Ok(mut g) = TRAY_INFO.lock() {
            *g = (title.to_string(), playing);
        }
        let tip = if title.is_empty() { String::new() } else if artist.is_empty() { title.to_string() } else { format!("{} — {}", title, artist) };
        if tip != self.tray_tip && self.tray {
            self.tray_tip = tip;
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &self.nid());
            }
        }
    }

    /// Retire / remet le bouton de la barre des tâches (fenêtre « dans la zone de notification »).
    pub fn set_taskbar_button(&mut self, visible: bool) {
        if visible == self.tab {
            return;
        }
        unsafe {
            let r = if visible { self.list.AddTab(self.hwnd) } else { self.list.DeleteTab(self.hwnd) };
            if r.is_ok() {
                self.tab = visible;
                if visible {
                    self.added = false; // les boutons de miniature sont à remettre
                    self.attempts = 0;
                }
            }
        }
    }

    /// À appeler à chaque frame.
    pub fn update(&mut self, playing: bool) {
        if RECREATE_TRAY.swap(false, Ordering::Relaxed) {
            self.tray_add();
        }
        if !self.tab {
            return;
        }
        if RECREATE.swap(false, Ordering::Relaxed) {
            self.added = false;
            self.attempts = 0;
        }
        unsafe {
            if !self.added {
                // le bouton de la barre des tâches peut ne pas exister aux premières frames
                if self.attempts > 600 {
                    return;
                }
                self.attempts += 1;
                if self.list.ThumbBarAddButtons(self.hwnd, &self.buttons(playing)).is_ok() {
                    self.added = true;
                    self.shown_playing = Some(playing);
                }
                return;
            }
            if self.shown_playing != Some(playing) && self.list.ThumbBarUpdateButtons(self.hwnd, &self.buttons(playing)).is_ok() {
                self.shown_playing = Some(playing);
            }
        }
    }
}
