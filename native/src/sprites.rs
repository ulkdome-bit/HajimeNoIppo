use crate::data::FighterId;
use image::{GenericImageView, RgbaImage};
use macroquad::prelude::{FilterMode, Image, Texture2D};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pose {
    Idle,
    Guard,
    Jab,
    Heavy,
    Hitstun,
    Down,
    // Optional expansion sheet (_ext.jpg) poses with automatic fallback to base 6 poses
    BodyGuard,
    BodyBlow,
    Signature,
    WalkA,
    WalkB,
    Clinch,
    // Optional 4x2 attack keyframe sheet 1 (_atk1.jpg)
    JabWindup,
    JabRecoil,
    BodyJabExt,
    LiverWindup,
    LiverFollow,
    GazelleCoil,
    GazelleLaunch,
    GazelleFollow,
    // Optional 4x2 attack/utility sheet 2 (_atk2.jpg)
    DempseyBobL,
    DempseyHookL,
    DempseyBobR,
    DempseyHookR,
    SuperWeave,
    ClinchWindup,
    DizzyStun,
    Victory,
    // Dedicated 8-frame Dempsey Roll sheet (_dempsey.jpg)
    Dempsey1,
    Dempsey2,
    Dempsey3,
    Dempsey4,
    Dempsey5,
    Dempsey6,
    Dempsey7,
    Dempsey8,
}

const POSE_ORDER: [Pose; 6] = [
    Pose::Idle,
    Pose::Guard,
    Pose::Jab,
    Pose::Heavy,
    Pose::Hitstun,
    Pose::Down,
];

const EXT_POSE_ORDER: [Pose; 6] = [
    Pose::BodyGuard,
    Pose::BodyBlow,
    Pose::Signature,
    Pose::WalkA,
    Pose::WalkB,
    Pose::Clinch,
];

const ATK1_POSE_ORDER: [Pose; 8] = [
    Pose::JabWindup,
    Pose::JabRecoil,
    Pose::BodyJabExt,
    Pose::LiverWindup,
    Pose::LiverFollow,
    Pose::GazelleCoil,
    Pose::GazelleLaunch,
    Pose::GazelleFollow,
];

const ATK2_POSE_ORDER: [Pose; 8] = [
    Pose::DempseyBobL,
    Pose::DempseyHookL,
    Pose::DempseyBobR,
    Pose::DempseyHookR,
    Pose::SuperWeave,
    Pose::ClinchWindup,
    Pose::DizzyStun,
    Pose::Victory,
];

const DEMPSEY_POSE_ORDER: [Pose; 8] = [
    Pose::Dempsey1,
    Pose::Dempsey2,
    Pose::Dempsey3,
    Pose::Dempsey4,
    Pose::Dempsey5,
    Pose::Dempsey6,
    Pose::Dempsey7,
    Pose::Dempsey8,
];

pub struct SpriteFrame {
    pub tex: Texture2D,
    pub flash: Texture2D,
    pub ghost: Texture2D,
    pub w: f32,
    pub h: f32,
}

pub struct FighterSprites {
    pub poses: HashMap<Pose, SpriteFrame>,
    pub portrait: Option<Texture2D>,
}

pub struct SpriteBank {
    pub fighters: HashMap<FighterId, FighterSprites>,
    pub prompts: HashMap<String, Texture2D>,
    pub stages: HashMap<String, Texture2D>,
}

fn is_chroma_green(r: u8, g: u8, b: u8) -> bool {
    let rf = r as f32;
    let gf = g as f32;
    let bf = b as f32;
    gf > 110.0 && (gf - rf) > 32.0 && (gf - bf) > 32.0 && gf > rf * 1.22 && gf > bf * 1.22
}

fn rgba_to_texture(w: u32, h: u32, bytes: Vec<u8>) -> Texture2D {
    let mq_img = Image {
        width: w as u16,
        height: h as u16,
        bytes,
    };
    let tex = Texture2D::from_image(&mq_img);
    tex.set_filter(FilterMode::Linear);
    tex
}

fn process_cell(img: &RgbaImage, sx: u32, sy: u32, sw: u32, sh: u32) -> Option<SpriteFrame> {
    let mut buf = vec![0u8; (sw * sh * 4) as usize];
    let mut min_x = sw;
    let mut min_y = sh;
    let mut max_x = 0u32;
    let mut max_y = 0u32;

    for y in 0..sh {
        for x in 0..sw {
            let p = img.get_pixel(sx + x, sy + y);
            let r = p[0];
            let mut g = p[1];
            let b = p[2];
            let mut a = 255u8;

            if is_chroma_green(r, g, b) {
                a = 0;
            } else {
                let max_rb = r.max(b);
                if g > max_rb.saturating_add(12) && g > 75 {
                    let excess = g - max_rb;
                    if excess > 48 && g > 130 {
                        let fade = (excess as i32 - 48) * 5;
                        a = (255 - fade).clamp(0, 255) as u8;
                    }
                    g = max_rb;
                }
            }

            let idx = ((y * sw + x) * 4) as usize;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = a;

            if a > 28 {
                if x < min_x { min_x = x; }
                if x > max_x { max_x = x; }
                if y < min_y { min_y = y; }
                if y > max_y { max_y = y; }
            }
        }
    }

    if max_x <= min_x || max_y <= min_y {
        return None;
    }

    let pad = 2u32;
    let tx = min_x.saturating_sub(pad);
    let ty = min_y.saturating_sub(pad);
    let tw = (max_x - min_x + 1 + pad * 2).min(sw - tx);
    let th = (max_y - min_y + 1 + pad * 2).min(sh - ty);

    let mut trim_bytes = vec![0u8; (tw * th * 4) as usize];
    let mut flash_bytes = vec![0u8; (tw * th * 4) as usize];
    let mut ghost_bytes = vec![0u8; (tw * th * 4) as usize];

    for y in 0..th {
        for x in 0..tw {
            let si = (((ty + y) * sw + (tx + x)) * 4) as usize;
            let di = ((y * tw + x) * 4) as usize;
            let a = buf[si + 3];
            trim_bytes[di..di + 4].copy_from_slice(&buf[si..si + 4]);

            flash_bytes[di] = 255;
            flash_bytes[di + 1] = 255;
            flash_bytes[di + 2] = 255;
            flash_bytes[di + 3] = a;

            ghost_bytes[di] = 15;
            ghost_bytes[di + 1] = 15;
            ghost_bytes[di + 2] = 19;
            ghost_bytes[di + 3] = a;
        }
    }

    Some(SpriteFrame {
        tex: rgba_to_texture(tw, th, trim_bytes),
        flash: rgba_to_texture(tw, th, flash_bytes),
        ghost: rgba_to_texture(tw, th, ghost_bytes),
        w: tw as f32,
        h: th as f32,
    })
}

pub fn resolve_assets_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    let candidates = [
        exe_dir.join("assets"),
        exe_dir.join("web").join("assets"),
        PathBuf::from("assets"),
        PathBuf::from("../assets"),
        PathBuf::from("../../assets"),
    ];
    for c in candidates {
        if c.join("sprites").is_dir() {
            return c;
        }
    }
    PathBuf::from("f:/Hajime/assets")
}

fn load_portrait(path: &Path) -> Option<Texture2D> {
    let dyn_img = image::open(path).ok()?;
    let (w, h) = dyn_img.dimensions();
    let rgba = dyn_img.to_rgba8();
    Some(rgba_to_texture(w, h, rgba.into_raw()))
}

fn find_empty_row(img: &RgbaImage, y0: u32, y1: u32) -> u32 {
    let w = img.width();
    let mut best_y = (y0 + y1) / 2;
    let mut best_count = u32::MAX;
    for y in y0..y1 {
        let mut count = 0u32;
        for x in (0..w).step_by(2) {
            let p = img.get_pixel(x, y);
            if !is_chroma_green(p[0], p[1], p[2]) {
                count += 1;
            }
        }
        if count < best_count {
            best_count = count;
            best_y = y;
        }
    }
    best_y
}

fn find_empty_col(img: &RgbaImage, y0: u32, y1: u32, x0: u32, x1: u32) -> u32 {
    let mut best_x = (x0 + x1) / 2;
    let mut best_count = u32::MAX;
    for x in x0..x1 {
        let mut count = 0u32;
        for y in (y0..y1).step_by(2) {
            let p = img.get_pixel(x, y);
            if !is_chroma_green(p[0], p[1], p[2]) {
                count += 1;
            }
        }
        if count < best_count {
            best_count = count;
            best_x = x;
        }
    }
    best_x
}

fn load_sheet_into_map(path: &Path, order: &[Pose; 6], poses: &mut HashMap<Pose, SpriteFrame>) {
    if let Ok(dyn_img) = image::open(path) {
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();

        // Automatically detect exact empty green corridors between all 6 poses
        let row_split = find_empty_row(&rgba, (h as f32 * 0.42) as u32, (h as f32 * 0.58) as u32);
        let top_x1 = find_empty_col(&rgba, 0, row_split, (w as f32 * 0.24) as u32, (w as f32 * 0.44) as u32);
        let top_x2 = find_empty_col(&rgba, 0, row_split, (w as f32 * 0.54) as u32, (w as f32 * 0.74) as u32);
        let bot_x1 = find_empty_col(&rgba, row_split, h, (w as f32 * 0.24) as u32, (w as f32 * 0.44) as u32);
        let bot_x2 = find_empty_col(&rgba, row_split, h, (w as f32 * 0.52) as u32, (w as f32 * 0.72) as u32);

        let rects = [
            (0, 0, top_x1, row_split),
            (top_x1, 0, top_x2 - top_x1, row_split),
            (top_x2, 0, w - top_x2, row_split),
            (0, row_split, bot_x1, h - row_split),
            (bot_x1, row_split, bot_x2 - bot_x1, h - row_split),
            (bot_x2, row_split, w - bot_x2, h - row_split),
        ];

        for (idx, (sx, sy, sw, sh)) in rects.iter().enumerate() {
            if *sw > 4 && *sh > 4 {
                if let Some(frame) = process_cell(&rgba, *sx, *sy, *sw, *sh) {
                    poses.insert(order[idx], frame);
                }
            }
        }
    }
}

fn load_4x2_sheet_into_map(path: &Path, order: &[Pose; 8], poses: &mut HashMap<Pose, SpriteFrame>) {
    if let Ok(dyn_img) = image::open(path) {
        let rgba = dyn_img.to_rgba8();
        let (w, h) = rgba.dimensions();

        let row_split = find_empty_row(&rgba, (h as f32 * 0.42) as u32, (h as f32 * 0.58) as u32);
        let top_x1 = find_empty_col(&rgba, 0, row_split, (w as f32 * 0.18) as u32, (w as f32 * 0.32) as u32);
        let top_x2 = find_empty_col(&rgba, 0, row_split, (w as f32 * 0.43) as u32, (w as f32 * 0.57) as u32);
        let top_x3 = find_empty_col(&rgba, 0, row_split, (w as f32 * 0.68) as u32, (w as f32 * 0.82) as u32);

        let bot_x1 = find_empty_col(&rgba, row_split, h, (w as f32 * 0.18) as u32, (w as f32 * 0.32) as u32);
        let bot_x2 = find_empty_col(&rgba, row_split, h, (w as f32 * 0.43) as u32, (w as f32 * 0.57) as u32);
        let bot_x3 = find_empty_col(&rgba, row_split, h, (w as f32 * 0.68) as u32, (w as f32 * 0.82) as u32);

        let rects = [
            (0, 0, top_x1, row_split),
            (top_x1, 0, top_x2 - top_x1, row_split),
            (top_x2, 0, top_x3 - top_x2, row_split),
            (top_x3, 0, w - top_x3, row_split),
            (0, row_split, bot_x1, h - row_split),
            (bot_x1, row_split, bot_x2 - bot_x1, h - row_split),
            (bot_x2, row_split, bot_x3 - bot_x2, h - row_split),
            (bot_x3, row_split, w - bot_x3, h - row_split),
        ];

        for (idx, (sx, sy, sw, sh)) in rects.iter().enumerate() {
            if *sw > 4 && *sh > 4 {
                if let Some(frame) = process_cell(&rgba, *sx, *sy, *sw, *sh) {
                    poses.insert(order[idx], frame);
                }
            }
        }
    }
}

impl SpriteBank {
    pub fn load_all() -> Self {
        let assets = resolve_assets_dir();
        let mut fighters = HashMap::new();

        for id in crate::data::ALL_FIGHTER_IDS {
            let key = id.key_str();
            let sheet_path = assets.join("sprites").join(format!("{key}.jpg"));
            let ext_jpg = assets.join("sprites").join(format!("{key}_ext.jpg"));
            let ext_png = assets.join("sprites").join(format!("{key}_ext.png"));
            let portrait_path = assets.join(format!("{key}.jpg"));

            let mut poses = HashMap::new();
            load_sheet_into_map(&sheet_path, &POSE_ORDER, &mut poses);
            if ext_jpg.exists() {
                load_sheet_into_map(&ext_jpg, &EXT_POSE_ORDER, &mut poses);
            } else if ext_png.exists() {
                load_sheet_into_map(&ext_png, &EXT_POSE_ORDER, &mut poses);
            }
            let atk1_jpg = assets.join("sprites").join(format!("{key}_atk1.jpg"));
            let atk1_png = assets.join("sprites").join(format!("{key}_atk1.png"));
            if atk1_jpg.exists() {
                load_4x2_sheet_into_map(&atk1_jpg, &ATK1_POSE_ORDER, &mut poses);
            } else if atk1_png.exists() {
                load_4x2_sheet_into_map(&atk1_png, &ATK1_POSE_ORDER, &mut poses);
            }
            let atk2_jpg = assets.join("sprites").join(format!("{key}_atk2.jpg"));
            let atk2_png = assets.join("sprites").join(format!("{key}_atk2.png"));
            if atk2_jpg.exists() {
                load_4x2_sheet_into_map(&atk2_jpg, &ATK2_POSE_ORDER, &mut poses);
            } else if atk2_png.exists() {
                load_4x2_sheet_into_map(&atk2_png, &ATK2_POSE_ORDER, &mut poses);
            }
            let demp_jpg = assets.join("sprites").join(format!("{key}_dempsey.jpg"));
            let demp_png = assets.join("sprites").join(format!("{key}_dempsey.png"));
            if demp_jpg.exists() {
                load_4x2_sheet_into_map(&demp_jpg, &DEMPSEY_POSE_ORDER, &mut poses);
            } else if demp_png.exists() {
                load_4x2_sheet_into_map(&demp_png, &DEMPSEY_POSE_ORDER, &mut poses);
            }

            let portrait = load_portrait(&portrait_path);
            fighters.insert(id, FighterSprites { poses, portrait });
        }

        let mut prompts = HashMap::new();
        let prompt_keys = [
            "south", "east", "west", "north", "lb", "rb", "lt", "rt", "start", "dpad_left",
            "dpad_right",
        ];
        for brand in ["xbox", "ps"] {
            for pk in prompt_keys {
                let p = assets.join("prompts").join(brand).join(format!("{pk}.png"));
                if let Some(tex) = load_portrait(&p) {
                    prompts.insert(format!("{brand}/{pk}"), tex);
                }
            }
        }
        let key_dir = assets.join("prompts").join("key");
        if let Ok(entries) = std::fs::read_dir(&key_dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()) == Some("png") {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        if let Some(tex) = load_portrait(&p) {
                            prompts.insert(format!("key/{stem}"), tex);
                        }
                    }
                }
            }
        }

        let mut stages = HashMap::new();
        for key in ["korakuen", "kamogawa", "osaka"] {
            let jpg = assets.join("stages").join(format!("{key}.jpg"));
            let png = assets.join("stages").join(format!("{key}.png"));
            let tex = if jpg.exists() {
                load_portrait(&jpg)
            } else if png.exists() {
                load_portrait(&png)
            } else {
                None
            };
            if let Some(t) = tex {
                stages.insert(key.to_string(), t);
            }
        }

        Self { fighters, prompts, stages }
    }

    pub fn get_stage(&self, key: &str) -> Option<&Texture2D> {
        self.stages.get(key)
    }

    pub fn get_prompt(&self, is_ps: bool, key: &str) -> Option<&Texture2D> {
        let prefix = if is_ps { "ps" } else { "xbox" };
        self.prompts.get(&format!("{prefix}/{key}"))
    }

    pub fn get_key_prompt(&self, key: &str) -> Option<&Texture2D> {
        self.prompts
            .get(&format!("key/{key}"))
            .or_else(|| self.prompts.get("key/outline"))
    }

    pub fn has_pose(&self, id: FighterId, pose: Pose) -> bool {
        self.fighters.get(&id).map(|f| f.poses.contains_key(&pose)).unwrap_or(false)
    }

    pub fn get_pose(&self, id: FighterId, pose: Pose) -> Option<&SpriteFrame> {
        let f = self.fighters.get(&id)?;
        if let Some(sp) = f.poses.get(&pose) {
            return Some(sp);
        }
        let fallback = match pose {
            Pose::BodyGuard | Pose::WalkB | Pose::Clinch | Pose::SuperWeave | Pose::ClinchWindup
            | Pose::DempseyBobL | Pose::DempseyBobR | Pose::Dempsey1 | Pose::Dempsey2
            | Pose::Dempsey3 | Pose::Dempsey6 => Pose::Guard,
            Pose::BodyBlow | Pose::Signature | Pose::LiverFollow | Pose::GazelleLaunch
            | Pose::GazelleFollow | Pose::DempseyHookR | Pose::Dempsey4 | Pose::Dempsey8 => Pose::Heavy,
            Pose::BodyJabExt => {
                return f.poses.get(&Pose::BodyBlow).or_else(|| f.poses.get(&Pose::Jab)).or_else(|| f.poses.get(&Pose::Idle));
            }
            Pose::JabRecoil | Pose::DempseyHookL | Pose::Dempsey5 | Pose::Dempsey7 => Pose::Jab,
            Pose::DizzyStun => Pose::Hitstun,
            Pose::WalkA | Pose::JabWindup | Pose::LiverWindup | Pose::GazelleCoil | Pose::Victory => Pose::Idle,
            _ => Pose::Idle,
        };
        f.poses.get(&fallback).or_else(|| f.poses.get(&Pose::Idle))
    }

    pub fn get_portrait(&self, id: FighterId) -> Option<&Texture2D> {
        self.fighters.get(&id)?.portrait.as_ref()
    }
}
