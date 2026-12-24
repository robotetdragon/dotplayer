//! Essais de bout en bout (versions de développement seulement).
//! DOTPLAYER_ESSAI="attend:2000;touche:J;souris:900,90;photo:a.rgba;fin" rejoue ces gestes dans la vraie fenêtre.

use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, ViewportCommand};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub struct Essai {
    pas: VecDeque<String>,
    attente: Option<Instant>,
    relache: Option<Pos2>,
    photo: Option<String>,
    pos: Option<Pos2>,
}

impl Essai {
    pub fn depuis_env() -> Option<Self> {
        let s = std::env::var("DOTPLAYER_ESSAI").ok()?;
        Some(Self { pas: s.split(';').map(str::to_owned).collect(), attente: None, relache: None, photo: None, pos: None })
    }

    pub fn joue(&mut self, ctx: &Context, raw: &mut RawInput) {
        ctx.request_repaint();
        raw.focused = true;
        raw.events.retain(|e| matches!(e, Event::Screenshot { .. }));
        if let Some(chemin) = &self.photo {
            let image = raw.events.iter().find_map(|e| if let Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None });
            let Some(i) = image else { return };
            let mut o = Vec::with_capacity(8 + i.pixels.len() * 4);
            o.extend((i.size[0] as u32).to_le_bytes());
            o.extend((i.size[1] as u32).to_le_bytes());
            i.pixels.iter().for_each(|p| o.extend(p.to_array()));
            if let Err(e) = std::fs::write(chemin, o) {
                eprintln!("photo : {e}");
            }
            self.photo = None;
        }
        if let Some(p) = self.relache.take() {
            raw.events.push(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            return;
        }
        if self.attente.is_some_and(|t| Instant::now() < t) {
            return;
        }
        self.attente = None;
        let Some(pas) = self.pas.pop_front() else { return };
        let (nom, arg) = pas.split_once(':').unwrap_or((pas.as_str(), ""));
        let point = || {
            let (x, y) = arg.split_once(',').expect("x,y");
            Pos2::new(x.parse().expect("x"), y.parse().expect("y"))
        };
        match nom {
            "attend" => self.attente = Some(Instant::now() + Duration::from_millis(arg.parse().expect("ms"))),
            "souris" => {
                self.pos = Some(point());
                raw.events.push(Event::PointerMoved(point()));
            }
            "clic" => {
                let p = point();
                if self.pos != Some(p) {
                    self.pos = Some(p);
                    raw.events.push(Event::PointerMoved(p));
                    self.pas.push_front(pas.clone());
                } else {
                    raw.events.push(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                    self.relache = Some(p);
                }
            }
            // de quoi faire glisser : presse, souris, lache
            "presse" | "lache" => {
                raw.events.push(Event::PointerMoved(point()));
                raw.events.push(Event::PointerButton { pos: point(), button: PointerButton::Primary, pressed: nom == "presse", modifiers: Modifiers::NONE });
            }
            "molette" => raw.events.push(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, arg.parse().expect("delta")),
                modifiers: Modifiers::NONE,
            }),
            "touche" => {
                let key = Key::from_name(arg).expect("touche inconnue");
                raw.events.push(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
                raw.events.push(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
            }
            "texte" => raw.events.push(Event::Text(arg.into())),
            "photo" => {
                self.photo = Some(arg.into());
                ctx.send_viewport_cmd(ViewportCommand::Screenshot);
            }
            "taille" => {
                let p = point();
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(p.to_vec2()));
            }
            "fin" => std::process::exit(0),
            _ => panic!("pas inconnu : {nom}"),
        }
    }
}
