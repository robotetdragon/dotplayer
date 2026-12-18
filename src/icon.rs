//! Icône de l'application, dessinée par code (partagée avec build.rs).
#![allow(dead_code)]


/// Distance signée à un rectangle arrondi centré (négative à l'intérieur).
fn rounded_rect_sd(x: f32, y: f32, c: f32, half: f32, r: f32) -> f32 {
    let qx = (x - c).abs() - (half - r);
    let qy = (y - c).abs() - (half - r);
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

/// Icône carrée : boîtier gris clair, écran noir arrondi, gros point orange au
/// centre entouré d'une couronne de points éteints (omise aux petites tailles).
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let u = s / 56.0; // unités du dessin de référence (56 × 56)
    let c = s / 2.0;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let body = [0xEC as f32, 0xEC as f32, 0xEA as f32];
    let screen = [0x14 as f32; 3];
    let dim = [0x3A as f32; 3];
    let orange = [0xFF as f32, 0x4F as f32, 0x00 as f32];
    // couronne : périmètre d'une grille 4 × 4 au pas de 8
    let mut ring = Vec::new();
    if size >= 32 {
        for a in 0..4 {
            for b in 0..4 {
                if a == 0 || a == 3 || b == 0 || b == 3 {
                    ring.push(((16.0 + 8.0 * a as f32) * u, (16.0 + 8.0 * b as f32) * u));
                }
            }
        }
    }
    let inset = if size >= 32 { 7.0 } else { 5.0 };
    let dot_r = if size >= 32 { 7.5 } else { 10.0 } * u;
    let blend = |col: &mut [f32; 3], over: [f32; 3], a: f32| {
        for k in 0..3 {
            col[k] = col[k] * (1.0 - a) + over[k] * a;
        }
    };
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let a_body = (0.5 - rounded_rect_sd(fx, fy, c, c, 12.0 * u)).clamp(0.0, 1.0);
            let mut col = body;
            let a_screen = (0.5 - rounded_rect_sd(fx, fy, c, c - inset * u, 8.0 * u)).clamp(0.0, 1.0);
            blend(&mut col, screen, a_screen);
            for &(cx, cy) in &ring {
                let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                blend(&mut col, dim, (2.2 * u - d + 0.5).clamp(0.0, 1.0));
            }
            let d = ((fx - c).powi(2) + (fy - c).powi(2)).sqrt();
            blend(&mut col, orange, (dot_r - d + 0.5).clamp(0.0, 1.0));
            let i = ((y * size + x) * 4) as usize;
            px[i] = col[0] as u8;
            px[i + 1] = col[1] as u8;
            px[i + 2] = col[2] as u8;
            px[i + 3] = (a_body * 255.0) as u8;
        }
    }
    px
}

pub fn make_ico() -> Vec<u8> {
    let sizes = [16u32, 32, 48, 256];
    let mut images = Vec::new();
    for &sz in &sizes {
        let rgba = icon_rgba(sz);
        let mut img = Vec::new();
        img.extend_from_slice(&40u32.to_le_bytes());
        img.extend_from_slice(&(sz as i32).to_le_bytes());
        img.extend_from_slice(&((sz * 2) as i32).to_le_bytes());
        img.extend_from_slice(&1u16.to_le_bytes());
        img.extend_from_slice(&32u16.to_le_bytes());
        img.extend_from_slice(&[0u8; 24]);
        for y in (0..sz).rev() {
            for x in 0..sz {
                let i = ((y * sz + x) * 4) as usize;
                img.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
            }
        }
        // masque ET : 1 = transparent (utilisé par Windows en repli)
        let mask_row = ((sz + 31) / 32) * 4;
        for y in (0..sz).rev() {
            let mut row = vec![0u8; mask_row as usize];
            for x in 0..sz {
                if rgba[((y * sz + x) * 4 + 3) as usize] < 128 {
                    row[(x / 8) as usize] |= 0x80 >> (x % 8);
                }
            }
            img.extend_from_slice(&row);
        }
        images.push((sz, img));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (sz, img) in &images {
        let b = if *sz >= 256 { 0 } else { *sz as u8 };
        out.extend_from_slice(&[b, b, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for (_, img) in images {
        out.extend_from_slice(&img);
    }
    out
}

