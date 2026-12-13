use macroquad::prelude::Color;

pub const FPS: f32 = 60.0;
pub const FRAME: f32 = 1.0 / FPS;

pub const VIRTUAL_W: f32 = 1100.0;
pub const VIRTUAL_H: f32 = 600.0;
pub const RING_LEFT: f32 = 115.0;
pub const RING_RIGHT: f32 = 985.0;
pub const RING_FLOOR_Y: f32 = 505.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StageId {
    KorakuenHall,
    KamogawaGym,
    OsakaArena,
}

impl StageId {
    pub fn next(self) -> Self {
        match self {
            StageId::KorakuenHall => StageId::KamogawaGym,
            StageId::KamogawaGym => StageId::OsakaArena,
            StageId::OsakaArena => StageId::KorakuenHall,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StageId::KorakuenHall => "KORAKUEN HALL",
            StageId::KamogawaGym => "KAMOGAWA GYM",
            StageId::OsakaArena => "OSAKA ARENA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoveId {
    Jab,
    BodyJab,
    Liver,
    BodyCounter,
    WhipUpper,
    TigerBody,
    Gazelle,
    Dempsey,
    JoltCounter,
    FlickerJab,
    LowFlicker,
    ChoppingRight,
    Smash,
    Clinch,
    WolfUpper,
    WhiteFang,
    HawkBody,
    ChampCross,
    RedLightning,
    ReaperBarrage,
    TigerSmash,
    HienFang,
    BeetleUpper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveHeight {
    Mid,      // Blocked by both High & Body Guard
    Overhead, // Beats Body Guard, blocked by High Guard
    Body,     // Beats High Guard, blocked by Body Guard
    Clinch,   // Beats BOTH Guards (unblockable shove/guard-peel)
}

impl MoveHeight {
    pub fn label(self) -> &'static str {
        match self {
            MoveHeight::Mid => "MID",
            MoveHeight::Overhead => "OVERHEAD",
            MoveHeight::Body => "BODY",
            MoveHeight::Clinch => "UNBLOCKABLE",
        }
    }
}

impl MoveId {
    pub fn key_str(self) -> &'static str {
        match self {
            MoveId::Jab => "jab",
            MoveId::BodyJab => "bodyJab",
            MoveId::Liver => "liver",
            MoveId::BodyCounter => "bodyCounter",
            MoveId::WhipUpper => "whipUpper",
            MoveId::TigerBody => "tigerBody",
            MoveId::Gazelle => "gazelle",
            MoveId::Dempsey => "dempsey",
            MoveId::JoltCounter => "joltCounter",
            MoveId::FlickerJab => "flickerJab",
            MoveId::LowFlicker => "lowFlicker",
            MoveId::ChoppingRight => "choppingRight",
            MoveId::Smash => "smash",
            MoveId::Clinch => "clinch",
            MoveId::WolfUpper => "wolfUpper",
            MoveId::WhiteFang => "whiteFang",
            MoveId::HawkBody => "hawkBody",
            MoveId::ChampCross => "champCross",
            MoveId::RedLightning => "redLightning",
            MoveId::ReaperBarrage => "reaperBarrage",
            MoveId::TigerSmash => "tigerSmash",
            MoveId::HienFang => "hienFang",
            MoveId::BeetleUpper => "beetleUpper",
        }
    }

    pub fn is_super(self) -> bool {
        matches!(
            self,
            MoveId::Dempsey
                | MoveId::RedLightning
                | MoveId::ReaperBarrage
                | MoveId::TigerSmash
                | MoveId::HienFang
                | MoveId::BeetleUpper
        )
    }

    pub fn is_barrage(self) -> bool {
        matches!(self, MoveId::Dempsey | MoveId::ReaperBarrage | MoveId::HienFang)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitType {
    Light,
    Heavy,
    Counter,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct MoveData {
    pub id: MoveId,
    pub name: &'static str,
    pub startup_f: i32,
    pub active_f: i32,
    pub recovery_f: i32,
    pub hitstun_f: i32,
    pub blockstun_f: i32,
    pub hitstop_f: i32,
    pub blockstop_f: i32,
    pub range: f32,
    pub damage: f32,
    pub guard_damage: f32,
    pub stamina_cost: f32,
    pub knockback: f32,
    pub hit_type: HitType,
    pub spirit_gain: f32,
    pub jp_sfx: &'static str,
    pub sfx_sub: &'static str,
    pub height: MoveHeight,
    pub is_body: bool,
    pub lunge: f32,
    pub cut_in: bool,
    pub light_armor: bool,
    pub cancel_on_block: bool,
    pub cancels_into: &'static [MoveId],
    pub can_cancel_weave: bool,
    pub accent: Color,
}

impl MoveData {
    pub fn startup(&self) -> f32 { self.startup_f as f32 * FRAME }
    pub fn active(&self) -> f32 { self.active_f as f32 * FRAME }
    pub fn recovery(&self) -> f32 { self.recovery_f as f32 * FRAME }
    pub fn blockstun(&self) -> f32 { self.blockstun_f as f32 * FRAME }
    pub fn hitstop(&self) -> f32 { self.hitstop_f as f32 * FRAME }
    pub fn blockstop(&self) -> f32 { self.blockstop_f as f32 * FRAME }
}

pub fn get_move(id: MoveId) -> MoveData {
    match id {
        MoveId::Jab => MoveData {
            id, name: "JAB", startup_f: 5, active_f: 4, recovery_f: 8,
            hitstun_f: 15, blockstun_f: 11, hitstop_f: 5, blockstop_f: 4,
            range: 124.0, damage: 8.0, guard_damage: 4.0, stamina_cost: 7.0,
            knockback: 22.0, hit_type: HitType::Light, spirit_gain: 7.0,
            jp_sfx: "シュッ!", sfx_sub: "JAB!", height: MoveHeight::Mid, is_body: false, lunge: 14.0, cut_in: false,
            light_armor: false, cancel_on_block: true,
            cancels_into: &[
                MoveId::Jab, MoveId::BodyJab,
                MoveId::Liver, MoveId::BodyCounter, MoveId::TigerBody,
                MoveId::WolfUpper, MoveId::HawkBody,
                MoveId::JoltCounter, MoveId::RedLightning,
            ],
            can_cancel_weave: true,
            accent: Color::from_rgba(18, 18, 22, 255),
        },
        MoveId::BodyJab => MoveData {
            id, name: "BODY JAB", startup_f: 6, active_f: 4, recovery_f: 9,
            hitstun_f: 16, blockstun_f: 11, hitstop_f: 5, blockstop_f: 4,
            range: 114.0, damage: 7.0, guard_damage: 5.0, stamina_cost: 7.0,
            knockback: 18.0, hit_type: HitType::Light, spirit_gain: 7.0,
            jp_sfx: "ボッ!", sfx_sub: "BODY JAB!", height: MoveHeight::Body, is_body: true, lunge: 16.0, cut_in: false,
            light_armor: false, cancel_on_block: true,
            cancels_into: &[
                MoveId::Jab,
                MoveId::Liver, MoveId::BodyCounter, MoveId::TigerBody,
                MoveId::WolfUpper, MoveId::HawkBody,
                MoveId::Gazelle, MoveId::JoltCounter, MoveId::Smash,
                MoveId::WhiteFang, MoveId::ChampCross,
            ],
            can_cancel_weave: true,
            accent: Color::from_rgba(217, 38, 38, 255),
        },
        MoveId::Liver => MoveData {
            id, name: "LIVER BLOW", startup_f: 10, active_f: 5, recovery_f: 15,
            hitstun_f: 26, blockstun_f: 16, hitstop_f: 6, blockstop_f: 4,
            range: 118.0, damage: 17.0, guard_damage: 12.0, stamina_cost: 16.0,
            knockback: 34.0, hit_type: HitType::Heavy, spirit_gain: 14.0,
            jp_sfx: "ドゴォン!!", sfx_sub: "LIVER BLOW!", height: MoveHeight::Body, is_body: true, lunge: 24.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::Gazelle, MoveId::Dempsey],
            can_cancel_weave: true,
            accent: Color::from_rgba(217, 38, 38, 255),
        },
        MoveId::BodyCounter => MoveData {
            id, name: "BODY COUNTER", startup_f: 9, active_f: 5, recovery_f: 14,
            hitstun_f: 26, blockstun_f: 15, hitstop_f: 6, blockstop_f: 4,
            range: 124.0, damage: 15.0, guard_damage: 10.0, stamina_cost: 14.0,
            knockback: 30.0, hit_type: HitType::Counter, spirit_gain: 14.0,
            jp_sfx: "ズバッ!!", sfx_sub: "BODY COUNTER!", height: MoveHeight::Body, is_body: true, lunge: 28.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::JoltCounter, MoveId::RedLightning],
            can_cancel_weave: true,
            accent: Color::from_rgba(14, 165, 233, 255),
        },
        MoveId::WhipUpper => MoveData {
            id, name: "WHIP UPPER", startup_f: 11, active_f: 5, recovery_f: 15,
            hitstun_f: 27, blockstun_f: 16, hitstop_f: 6, blockstop_f: 4,
            range: 136.0, damage: 16.0, guard_damage: 12.0, stamina_cost: 15.0,
            knockback: 32.0, hit_type: HitType::Heavy, spirit_gain: 14.0,
            jp_sfx: "ガッ!!", sfx_sub: "WHIP UPPER!", height: MoveHeight::Mid, is_body: false, lunge: 26.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::ChoppingRight, MoveId::ReaperBarrage],
            can_cancel_weave: true,
            accent: Color::from_rgba(168, 85, 247, 255),
        },
        MoveId::TigerBody => MoveData {
            id, name: "TIGER BODY", startup_f: 11, active_f: 5, recovery_f: 16,
            hitstun_f: 27, blockstun_f: 17, hitstop_f: 7, blockstop_f: 4,
            range: 120.0, damage: 19.0, guard_damage: 16.0, stamina_cost: 17.0,
            knockback: 36.0, hit_type: HitType::Heavy, spirit_gain: 15.0,
            jp_sfx: "ドゴッ!!", sfx_sub: "TIGER BODY!", height: MoveHeight::Body, is_body: true, lunge: 26.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::Smash, MoveId::TigerSmash],
            can_cancel_weave: true,
            accent: Color::from_rgba(245, 158, 11, 255),
        },
        MoveId::Gazelle => MoveData {
            id, name: "GAZELLE PUNCH", startup_f: 14, active_f: 6, recovery_f: 22,
            hitstun_f: 33, blockstun_f: 17, hitstop_f: 9, blockstop_f: 5,
            range: 132.0, damage: 25.0, guard_damage: 15.0, stamina_cost: 24.0,
            knockback: 64.0, hit_type: HitType::Heavy, spirit_gain: 18.0,
            jp_sfx: "バキッ!!", sfx_sub: "GAZELLE!!", height: MoveHeight::Overhead, is_body: false, lunge: 60.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::Liver, MoveId::Dempsey], can_cancel_weave: true,
            accent: Color::from_rgba(34, 197, 94, 255),
        },
        MoveId::Dempsey => MoveData {
            id, name: "DEMPSEY ROLL", startup_f: 12, active_f: 92, recovery_f: 20,
            hitstun_f: 22, blockstun_f: 16, hitstop_f: 4, blockstop_f: 3,
            range: 136.0, damage: 9.0, guard_damage: 7.0, stamina_cost: 0.0,
            knockback: 22.0, hit_type: HitType::Heavy, spirit_gain: 0.0,
            jp_sfx: "ゴゴゴゴ!!", sfx_sub: "DEMPSEY!!", height: MoveHeight::Mid, is_body: false, lunge: 18.0, cut_in: true,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[], can_cancel_weave: false,
            accent: Color::from_rgba(217, 38, 38, 255),
        },
        MoveId::JoltCounter => MoveData {
            id, name: "JOLT COUNTER", startup_f: 13, active_f: 6, recovery_f: 20,
            hitstun_f: 34, blockstun_f: 17, hitstop_f: 9, blockstop_f: 5,
            range: 148.0, damage: 24.0, guard_damage: 13.0, stamina_cost: 20.0,
            knockback: 56.0, hit_type: HitType::Counter, spirit_gain: 16.0,
            jp_sfx: "ザシュッ!!", sfx_sub: "JOLT COUNTER!!", height: MoveHeight::Overhead, is_body: false, lunge: 74.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::BodyCounter, MoveId::RedLightning], can_cancel_weave: true,
            accent: Color::from_rgba(14, 165, 233, 255),
        },
        MoveId::FlickerJab => MoveData {
            id, name: "FLICKER JAB", startup_f: 8, active_f: 5, recovery_f: 12,
            hitstun_f: 22, blockstun_f: 12, hitstop_f: 5, blockstop_f: 4,
            range: 184.0, damage: 10.0, guard_damage: 6.0, stamina_cost: 11.0,
            knockback: 16.0, hit_type: HitType::Light, spirit_gain: 8.0,
            jp_sfx: "ビシィッ!", sfx_sub: "FLICKER!", height: MoveHeight::Mid, is_body: false, lunge: 14.0, cut_in: false,
            light_armor: false, cancel_on_block: true,
            cancels_into: &[MoveId::FlickerJab, MoveId::LowFlicker, MoveId::WhipUpper, MoveId::ChoppingRight, MoveId::ReaperBarrage],
            can_cancel_weave: true,
            accent: Color::from_rgba(168, 85, 247, 255),
        },
        MoveId::LowFlicker => MoveData {
            id, name: "LOW FLICKER", startup_f: 9, active_f: 5, recovery_f: 13,
            hitstun_f: 21, blockstun_f: 12, hitstop_f: 5, blockstop_f: 4,
            range: 172.0, damage: 9.0, guard_damage: 6.0, stamina_cost: 11.0,
            knockback: 16.0, hit_type: HitType::Light, spirit_gain: 8.0,
            jp_sfx: "ピシッ!", sfx_sub: "LOW FLICKER!", height: MoveHeight::Body, is_body: true, lunge: 14.0, cut_in: false,
            light_armor: false, cancel_on_block: true,
            cancels_into: &[MoveId::FlickerJab, MoveId::LowFlicker, MoveId::WhipUpper, MoveId::ChoppingRight, MoveId::ReaperBarrage],
            can_cancel_weave: true,
            accent: Color::from_rgba(168, 85, 247, 255),
        },
        MoveId::ChoppingRight => MoveData {
            id, name: "CHOPPING RIGHT", startup_f: 15, active_f: 6, recovery_f: 23,
            hitstun_f: 34, blockstun_f: 18, hitstop_f: 9, blockstop_f: 5,
            range: 174.0, damage: 24.0, guard_damage: 16.0, stamina_cost: 22.0,
            knockback: 56.0, hit_type: HitType::Heavy, spirit_gain: 16.0,
            jp_sfx: "ドガァッ!!", sfx_sub: "CHOPPING RIGHT!!", height: MoveHeight::Overhead, is_body: false, lunge: 58.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::ReaperBarrage], can_cancel_weave: true,
            accent: Color::from_rgba(168, 85, 247, 255),
        },
        MoveId::Smash => MoveData {
            id, name: "SMASH", startup_f: 15, active_f: 7, recovery_f: 23,
            hitstun_f: 38, blockstun_f: 20, hitstop_f: 10, blockstop_f: 6,
            range: 138.0, damage: 30.0, guard_damage: 24.0, stamina_cost: 24.0,
            knockback: 66.0, hit_type: HitType::Heavy, spirit_gain: 18.0,
            jp_sfx: "ズドォン!!", sfx_sub: "SMASH!!", height: MoveHeight::Overhead, is_body: false, lunge: 58.0, cut_in: false,
            light_armor: true, cancel_on_block: false,
            cancels_into: &[MoveId::TigerBody, MoveId::TigerSmash], can_cancel_weave: true,
            accent: Color::from_rgba(245, 158, 11, 255),
        },
        MoveId::Clinch => MoveData {
            id, name: "CLINCH BREAK", startup_f: 10, active_f: 4, recovery_f: 15,
            hitstun_f: 19, blockstun_f: 20, hitstop_f: 6, blockstop_f: 4,
            range: 88.0, damage: 6.0, guard_damage: 14.0, stamina_cost: 12.0,
            knockback: 22.0, hit_type: HitType::Light, spirit_gain: 10.0,
            jp_sfx: "ガシッ!", sfx_sub: "GUARD PEEL!", height: MoveHeight::Clinch, is_body: false, lunge: 18.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::HawkBody], can_cancel_weave: false,
            accent: Color::from_rgba(245, 158, 11, 255),
        },
        MoveId::RedLightning => MoveData {
            id, name: "RED LIGHTNING", startup_f: 10, active_f: 7, recovery_f: 18,
            hitstun_f: 42, blockstun_f: 20, hitstop_f: 12, blockstop_f: 6,
            range: 176.0, damage: 38.0, guard_damage: 26.0, stamina_cost: 0.0,
            knockback: 118.0, hit_type: HitType::Counter, spirit_gain: 0.0,
            jp_sfx: "雷鳴!!", sfx_sub: "RED LIGHTNING!!", height: MoveHeight::Mid, is_body: false, lunge: 105.0, cut_in: true,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[], can_cancel_weave: false,
            accent: Color::from_rgba(14, 165, 233, 255),
        },
        MoveId::ReaperBarrage => MoveData {
            id, name: "REAPER BARRAGE", startup_f: 10, active_f: 76, recovery_f: 20,
            hitstun_f: 24, blockstun_f: 16, hitstop_f: 4, blockstop_f: 3,
            range: 192.0, damage: 10.0, guard_damage: 8.0, stamina_cost: 0.0,
            knockback: 22.0, hit_type: HitType::Heavy, spirit_gain: 0.0,
            jp_sfx: "死神連撃!!", sfx_sub: "REAPER BARRAGE!!", height: MoveHeight::Mid, is_body: false, lunge: 18.0, cut_in: true,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[], can_cancel_weave: false,
            accent: Color::from_rgba(168, 85, 247, 255),
        },
        MoveId::TigerSmash => MoveData {
            id, name: "TIGER SMASH", startup_f: 12, active_f: 8, recovery_f: 20,
            hitstun_f: 44, blockstun_f: 22, hitstop_f: 13, blockstop_f: 6,
            range: 162.0, damage: 48.0, guard_damage: 36.0, stamina_cost: 0.0,
            knockback: 132.0, hit_type: HitType::Heavy, spirit_gain: 0.0,
            jp_sfx: "猛虎粉砕!!", sfx_sub: "TIGER SMASH!!", height: MoveHeight::Overhead, is_body: false, lunge: 82.0, cut_in: true,
            light_armor: true, cancel_on_block: false,
            cancels_into: &[], can_cancel_weave: false,
            accent: Color::from_rgba(245, 158, 11, 255),
        },
        MoveId::WolfUpper => MoveData {
            id, name: "WOLF UPPER", startup_f: 9, active_f: 5, recovery_f: 14,
            hitstun_f: 27, blockstun_f: 12, hitstop_f: 6, blockstop_f: 4,
            range: 126.0, damage: 16.0, guard_damage: 11.0, stamina_cost: 14.0,
            knockback: 28.0, hit_type: HitType::Heavy, spirit_gain: 14.0,
            jp_sfx: "ガッ!!", sfx_sub: "WOLF UPPER!", height: MoveHeight::Mid, is_body: false, lunge: 26.0, cut_in: false,
            light_armor: false, cancel_on_block: true,
            cancels_into: &[MoveId::WhiteFang, MoveId::HienFang],
            can_cancel_weave: true,
            accent: Color::from_rgba(220, 38, 38, 255),
        },
        MoveId::WhiteFang => MoveData {
            id, name: "WHITE FANG", startup_f: 13, active_f: 6, recovery_f: 21,
            hitstun_f: 35, blockstun_f: 17, hitstop_f: 9, blockstop_f: 5,
            range: 144.0, damage: 26.0, guard_damage: 16.0, stamina_cost: 22.0,
            knockback: 58.0, hit_type: HitType::Heavy, spirit_gain: 17.0,
            jp_sfx: "白牙!!", sfx_sub: "WHITE FANG!!", height: MoveHeight::Overhead, is_body: false, lunge: 62.0, cut_in: false,
            light_armor: false, cancel_on_block: true,
            cancels_into: &[MoveId::BodyJab, MoveId::HienFang],
            can_cancel_weave: true,
            accent: Color::from_rgba(220, 38, 38, 255),
        },
        MoveId::HawkBody => MoveData {
            id, name: "CHAMP BODY", startup_f: 12, active_f: 5, recovery_f: 16,
            hitstun_f: 27, blockstun_f: 17, hitstop_f: 7, blockstop_f: 4,
            range: 126.0, damage: 20.0, guard_damage: 17.0, stamina_cost: 16.0,
            knockback: 34.0, hit_type: HitType::Heavy, spirit_gain: 15.0,
            jp_sfx: "ズドン!!", sfx_sub: "CHAMP BODY!", height: MoveHeight::Body, is_body: true, lunge: 28.0, cut_in: false,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[MoveId::ChampCross, MoveId::BeetleUpper],
            can_cancel_weave: true,
            accent: Color::from_rgba(234, 179, 8, 255),
        },
        MoveId::ChampCross => MoveData {
            id, name: "CHAMPION CROSS", startup_f: 17, active_f: 7, recovery_f: 25,
            hitstun_f: 37, blockstun_f: 19, hitstop_f: 10, blockstop_f: 6,
            range: 148.0, damage: 31.0, guard_damage: 22.0, stamina_cost: 24.0,
            knockback: 64.0, hit_type: HitType::Heavy, spirit_gain: 25.0,
            jp_sfx: "轟撃!!", sfx_sub: "CHAMP CROSS!!", height: MoveHeight::Overhead, is_body: false, lunge: 64.0, cut_in: false,
            light_armor: true, cancel_on_block: false,
            cancels_into: &[MoveId::BeetleUpper],
            can_cancel_weave: true,
            accent: Color::from_rgba(234, 179, 8, 255),
        },
        MoveId::HienFang => MoveData {
            id, name: "WHITE FANG BARRAGE", startup_f: 10, active_f: 64, recovery_f: 19,
            hitstun_f: 24, blockstun_f: 16, hitstop_f: 4, blockstop_f: 3,
            range: 154.0, damage: 11.0, guard_damage: 9.0, stamina_cost: 0.0,
            knockback: 22.0, hit_type: HitType::Heavy, spirit_gain: 0.0,
            jp_sfx: "白狼の牙!!", sfx_sub: "WHITE FANG!!", height: MoveHeight::Mid, is_body: false, lunge: 24.0, cut_in: true,
            light_armor: false, cancel_on_block: false,
            cancels_into: &[], can_cancel_weave: false,
            accent: Color::from_rgba(220, 38, 38, 255),
        },
        MoveId::BeetleUpper => MoveData {
            id, name: "WORLD CHAMP UPPER", startup_f: 13, active_f: 8, recovery_f: 19,
            hitstun_f: 46, blockstun_f: 22, hitstop_f: 13, blockstop_f: 6,
            range: 164.0, damage: 50.0, guard_damage: 36.0, stamina_cost: 0.0,
            knockback: 136.0, hit_type: HitType::Heavy, spirit_gain: 0.0,
            jp_sfx: "王者の一撃!!", sfx_sub: "WORLD CHAMP!!", height: MoveHeight::Overhead, is_body: false, lunge: 86.0, cut_in: true,
            light_armor: true, cancel_on_block: false,
            cancels_into: &[], can_cancel_weave: false,
            accent: Color::from_rgba(234, 179, 8, 255),
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FighterId {
    Ippo,
    Miyata,
    Mashiba,
    Sendo,
    Volg,
    Takamura,
}

impl FighterId {
    pub fn key_str(self) -> &'static str {
        match self {
            FighterId::Ippo => "ippo",
            FighterId::Miyata => "miyata",
            FighterId::Mashiba => "mashiba",
            FighterId::Sendo => "sendo",
            FighterId::Volg => "volg",
            FighterId::Takamura => "takamura",
        }
    }

    pub fn from_key_str(s: &str) -> Option<Self> {
        match s {
            "ippo" => Some(FighterId::Ippo),
            "miyata" => Some(FighterId::Miyata),
            "mashiba" => Some(FighterId::Mashiba),
            "sendo" => Some(FighterId::Sendo),
            "volg" => Some(FighterId::Volg),
            "takamura" => Some(FighterId::Takamura),
            _ => None,
        }
    }

    pub fn light_move(self) -> MoveId {
        match self {
            FighterId::Mashiba => MoveId::FlickerJab,
            _ => MoveId::Jab,
        }
    }

    pub fn low_light_move(self) -> MoveId {
        match self {
            FighterId::Mashiba => MoveId::LowFlicker,
            _ => MoveId::BodyJab,
        }
    }

    pub fn med_move(self) -> MoveId {
        match self {
            FighterId::Ippo => MoveId::Liver,
            FighterId::Miyata => MoveId::BodyCounter,
            FighterId::Mashiba => MoveId::WhipUpper,
            FighterId::Sendo => MoveId::TigerBody,
            FighterId::Volg => MoveId::WolfUpper,
            FighterId::Takamura => MoveId::HawkBody,
        }
    }

    pub fn heavy_move(self) -> MoveId {
        match self {
            FighterId::Ippo => MoveId::Gazelle,
            FighterId::Miyata => MoveId::JoltCounter,
            FighterId::Mashiba => MoveId::ChoppingRight,
            FighterId::Sendo => MoveId::Smash,
            FighterId::Volg => MoveId::WhiteFang,
            FighterId::Takamura => MoveId::ChampCross,
        }
    }

    pub fn super_move(self) -> MoveId {
        match self {
            FighterId::Ippo => MoveId::Dempsey,
            FighterId::Miyata => MoveId::RedLightning,
            FighterId::Mashiba => MoveId::ReaperBarrage,
            FighterId::Sendo => MoveId::TigerSmash,
            FighterId::Volg => MoveId::HienFang,
            FighterId::Takamura => MoveId::BeetleUpper,
        }
    }

    pub fn super_label(self) -> &'static str {
        match self {
            FighterId::Ippo => "DEMPSEY READY!",
            FighterId::Miyata => "RED LIGHTNING!",
            FighterId::Mashiba => "REAPER READY!",
            FighterId::Sendo => "TIGER SMASH!",
            FighterId::Volg => "WHITE FANG!",
            FighterId::Takamura => "WORLD CHAMP!",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AiProfile {
    pub guard_chance: f32,
    pub weave_chance: f32,
    pub counter_tendency: f32,
    pub special_move: MoveId,
    pub reaction_min: f32,
    pub reaction_max: f32,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct FighterConfig {
    pub id: FighterId,
    pub bout_number: usize,
    pub name: &'static str,
    pub short_name: &'static str,
    pub style: &'static str,
    pub trait_name: &'static str,
    pub trait_desc: &'static str,
    pub quote: &'static str,
    pub max_hp: f32,
    pub max_stamina: f32,
    pub speed: f32,
    pub height_scale: f32,
    pub weave_fwd_burst: f32,
    pub weave_back_burst: f32,
    pub weave_invuln_f: f32,
    pub weave_dur_f: f32,
    pub stamina_regen_mult: f32,
    pub accent: Color,
    pub ai_profile: Option<AiProfile>,
}

pub const PLAYER_CONFIG: FighterConfig = FighterConfig {
    id: FighterId::Ippo,
    bout_number: 0,
    name: "IPPO MAKUNOUCHI",
    short_name: "IPPO",
    style: "Peek-a-Boo In-Fighter",
    trait_name: "ENGINE REV",
    trait_desc: "Weave slip revs engine (+15% heavy dmg, fast step-in)",
    quote: "\"I want to know what it truly means to be strong!\"",
    max_hp: 165.0,
    max_stamina: 100.0,
    speed: 292.0,
    height_scale: 0.96,
    weave_fwd_burst: 640.0,
    weave_back_burst: 455.0,
    weave_invuln_f: 14.0,
    weave_dur_f: 15.0,
    stamina_regen_mult: 1.05,
    accent: Color::new(0.85, 0.15, 0.15, 1.0),
    ai_profile: Some(AiProfile {
        guard_chance: 0.34,
        weave_chance: 0.44,
        counter_tendency: 0.36,
        special_move: MoveId::Gazelle,
        reaction_min: 0.18,
        reaction_max: 0.36,
    }),
};

pub const VOLG_CONFIG: FighterConfig = FighterConfig {
    id: FighterId::Volg,
    bout_number: 4,
    name: "VOLG ZANGIEF",
    short_name: "VOLG",
    style: "Red Wolf - White Fang",
    trait_name: "WHITE FANG TRAP",
    trait_desc: "Wolf Upper cancels on block; Precision Guard +Stam/Spirit",
    quote: "\"A lone wolf never shows mercy in the ring.\"",
    max_hp: 170.0,
    max_stamina: 105.0,
    speed: 300.0,
    height_scale: 1.01,
    weave_fwd_burst: 585.0,
    weave_back_burst: 545.0,
    weave_invuln_f: 12.0,
    weave_dur_f: 14.0,
    stamina_regen_mult: 1.04,
    accent: Color::new(0.86, 0.15, 0.15, 1.0),
    ai_profile: Some(AiProfile {
        guard_chance: 0.44,
        weave_chance: 0.38,
        counter_tendency: 0.46,
        special_move: MoveId::WhiteFang,
        reaction_min: 0.17,
        reaction_max: 0.34,
    }),
};

pub const TAKAMURA_CONFIG: FighterConfig = FighterConfig {
    id: FighterId::Takamura,
    bout_number: 5,
    name: "MAMORU TAKAMURA",
    short_name: "TAKAMURA",
    style: "World Champion - Heavyweight",
    trait_name: "CHAMPION MIGHT",
    trait_desc: "2-hit armor on Champ Cross, huge clinch shove, slow regen",
    quote: "\"What can Takamura Mamoru do? ANYTHING!!\"",
    max_hp: 220.0,
    max_stamina: 125.0,
    speed: 250.0,
    height_scale: 1.09,
    weave_fwd_burst: 505.0,
    weave_back_burst: 440.0,
    weave_invuln_f: 10.0,
    weave_dur_f: 16.0,
    stamina_regen_mult: 0.86,
    accent: Color::new(0.92, 0.70, 0.03, 1.0),
    ai_profile: Some(AiProfile {
        guard_chance: 0.38,
        weave_chance: 0.42,
        counter_tendency: 0.48,
        special_move: MoveId::ChampCross,
        reaction_min: 0.15,
        reaction_max: 0.30,
    }),
};

pub fn fighter_config_by_id(id: FighterId, is_player: bool) -> FighterConfig {
    let mut cfg = match id {
        FighterId::Ippo => PLAYER_CONFIG,
        FighterId::Miyata => OPPONENTS[0],
        FighterId::Mashiba => OPPONENTS[1],
        FighterId::Sendo => OPPONENTS[2],
        FighterId::Volg => VOLG_CONFIG,
        FighterId::Takamura => TAKAMURA_CONFIG,
    };
    if is_player {
        match id {
            FighterId::Sendo => {
                cfg.max_hp = 180.0;
                cfg.max_stamina = 110.0;
            }
            FighterId::Mashiba => {
                cfg.max_hp = 170.0;
                cfg.max_stamina = 105.0;
            }
            FighterId::Takamura => {
                cfg.max_hp = 190.0;
                cfg.max_stamina = 115.0;
            }
            _ => {}
        }
    }
    cfg
}

pub const ALL_FIGHTER_IDS: [FighterId; 6] = [
    FighterId::Ippo,
    FighterId::Miyata,
    FighterId::Mashiba,
    FighterId::Sendo,
    FighterId::Volg,
    FighterId::Takamura,
];

pub const OPPONENTS: [FighterConfig; 3] = [
    FighterConfig {
        id: FighterId::Miyata,
        bout_number: 1,
        name: "ICHIRO MIYATA",
        short_name: "MIYATA",
        style: "Counter Specialist",
        trait_name: "LIGHTNING JOLT",
        trait_desc: "Counters deal 1.65x & refund Stam/Spirit; huge backstep",
        quote: "\"If you charge straight in, Makunouchi, my counter will end this in a flash.\"",
        max_hp: 150.0,
        max_stamina: 100.0,
        speed: 315.0,
        height_scale: 1.03,
        weave_fwd_burst: 590.0,
        weave_back_burst: 650.0,
        weave_invuln_f: 13.0,
        weave_dur_f: 13.0,
        stamina_regen_mult: 1.08,
        accent: Color::new(0.05, 0.65, 0.91, 1.0),
        ai_profile: Some(AiProfile {
            guard_chance: 0.42,
            weave_chance: 0.38,
            counter_tendency: 0.52,
            special_move: MoveId::JoltCounter,
            reaction_min: 0.24,
            reaction_max: 0.46,
        }),
    },
    FighterConfig {
        id: FighterId::Mashiba,
        bout_number: 2,
        name: "RYO MASHIBA",
        short_name: "MASHIBA",
        style: "Hitman Style - Flicker Jab",
        trait_name: "REAPER FLICKER x3",
        trait_desc: "Chain up to 3 Flickers in a row with extra guard pushback",
        quote: "\"Get past my Flicker if you can, shrimp. I will crush every dream you have.\"",
        max_hp: 175.0,
        max_stamina: 105.0,
        speed: 255.0,
        height_scale: 1.06,
        weave_fwd_burst: 495.0,
        weave_back_burst: 525.0,
        weave_invuln_f: 10.0,
        weave_dur_f: 15.0,
        stamina_regen_mult: 0.98,
        accent: Color::new(0.66, 0.33, 0.97, 1.0),
        ai_profile: Some(AiProfile {
            guard_chance: 0.36,
            weave_chance: 0.22,
            counter_tendency: 0.28,
            special_move: MoveId::ChoppingRight,
            reaction_min: 0.20,
            reaction_max: 0.42,
        }),
    },
    FighterConfig {
        id: FighterId::Sendo,
        bout_number: 3,
        name: "TAKESHI SENDO",
        short_name: "SENDO",
        style: "The Naniwa Tiger - Smash",
        trait_name: "TIGER BLOODLUST",
        trait_desc: "1.5x guard crush & chip; <40% HP boosts dmg & Smash speed",
        quote: "\"Come on, Makunouchi! Show me the fists that took down the East!\"",
        max_hp: 225.0,
        max_stamina: 130.0,
        speed: 295.0,
        height_scale: 1.03,
        weave_fwd_burst: 525.0,
        weave_back_burst: 450.0,
        weave_invuln_f: 10.0,
        weave_dur_f: 16.0,
        stamina_regen_mult: 0.96,
        accent: Color::new(0.96, 0.62, 0.04, 1.0),
        ai_profile: Some(AiProfile {
            guard_chance: 0.40,
            weave_chance: 0.34,
            counter_tendency: 0.44,
            special_move: MoveId::Smash,
            reaction_min: 0.15,
            reaction_max: 0.30,
        }),
    },
];
