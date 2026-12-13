use crate::data::{
    get_move, FighterConfig, FighterId, HitType, MoveHeight, MoveId, FPS, FRAME, RING_FLOOR_Y,
    RING_LEFT, RING_RIGHT,
};
use serde::Serialize;

const COMBO_SCALING: [f32; 6] = [1.0, 0.80, 0.64, 0.50, 0.40, 0.32];

pub fn combo_scale_for(combo: u32, is_super: bool) -> f32 {
    let idx = ((combo as usize).saturating_sub(1)).min(COMBO_SCALING.len() - 1);
    if is_super {
        COMBO_SCALING[idx].max(0.50)
    } else {
        COMBO_SCALING[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FighterState {
    Idle,
    Walk,
    Guard,
    Blockstun,
    Weave,
    Attack,
    Hitstun,
    Down,
    Victory,
}

impl FighterState {
    pub fn as_str(self) -> &'static str {
        match self {
            FighterState::Idle => "idle",
            FighterState::Walk => "walk",
            FighterState::Guard => "guard",
            FighterState::Blockstun => "blockstun",
            FighterState::Weave => "weave",
            FighterState::Attack => "attack",
            FighterState::Hitstun => "hitstun",
            FighterState::Down => "down",
            FighterState::Victory => "victory",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovePhase {
    None,
    Startup,
    Active,
    Recovery,
}

impl MovePhase {
    pub fn as_str(self) -> Option<&'static str> {
        match self {
            MovePhase::None => None,
            MovePhase::Startup => Some("startup"),
            MovePhase::Active => Some("active"),
            MovePhase::Recovery => Some("recovery"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectResult {
    None,
    Hit,
    Block,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FighterInput {
    pub move_x: i8,
    pub down: bool,
    pub guard: bool,
    pub weave: bool,
    pub attack: Option<MoveId>,
    pub dempsey: bool,
}

impl FighterInput {
    /// Pack a full frame's combat input into 2 bytes (u16) for UDP Rollback Netcode!
    /// Bits 0..=1: move_x (0=none, 1=left, 2=right)
    /// Bit 2: down (Body Guard / Down normals)
    /// Bit 3: guard
    /// Bit 4: weave
    /// Bits 5..=7: attack slot (0=None, 1=Light, 2=LowLight, 3=Med, 4=Heavy, 5=Clinch)
    /// Bit 8: super (dempsey)
    /// Bit 9: mash (knockdown recovery)
    pub fn to_net_bits(&self, fid: FighterId, mash: bool) -> u16 {
        let mut b: u16 = 0;
        if self.move_x < 0 {
            b |= 1;
        } else if self.move_x > 0 {
            b |= 2;
        }
        if self.down {
            b |= 1 << 2;
        }
        if self.guard {
            b |= 1 << 3;
        }
        if self.weave {
            b |= 1 << 4;
        }
        let atk_code: u16 = match self.attack {
            None => 0,
            Some(m) if m == fid.light_move() => 1,
            Some(m) if m == fid.low_light_move() => 2,
            Some(m) if m == fid.med_move() => 3,
            Some(m) if m == fid.heavy_move() => 4,
            Some(MoveId::Clinch) => 5,
            Some(_) => 1,
        };
        b |= (atk_code & 0x7) << 5;
        if self.dempsey {
            b |= 1 << 8;
        }
        if mash {
            b |= 1 << 9;
        }
        b
    }

    pub fn from_net_bits(bits: u16, fid: FighterId) -> (Self, bool) {
        let move_x = match bits & 0x3 {
            1 => -1,
            2 => 1,
            _ => 0,
        };
        let down = (bits & (1 << 2)) != 0;
        let guard = (bits & (1 << 3)) != 0;
        let weave = (bits & (1 << 4)) != 0;
        let attack = match (bits >> 5) & 0x7 {
            1 => Some(fid.light_move()),
            2 => Some(fid.low_light_move()),
            3 => Some(fid.med_move()),
            4 => Some(fid.heavy_move()),
            5 => Some(MoveId::Clinch),
            _ => None,
        };
        let dempsey = (bits & (1 << 8)) != 0;
        let mash = (bits & (1 << 9)) != 0;
        (
            Self {
                move_x,
                down,
                guard,
                weave,
                attack,
                dempsey,
            },
            mash,
        )
    }

    /// Strip one-shot edge triggers (attack/weave/super) for safer rollback prediction
    pub fn hold_only_bits(bits: u16) -> u16 {
        bits & 0x000F // keep move_x, down, guard only
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct MatchStats {
    pub landed: u32,
    pub thrown: u32,
    pub counters: u32,
    pub punishes: u32,
    pub weaves: u32,
    pub max_combo: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameTickTag {
    Idle,
    Startup,
    Active,
    Recovery,
    Hitstun,
    Blockstun,
    Weave,
}

/// Outbound events emitted during a fighter tick so the game controller can trigger audio/FX/logs
#[derive(Debug, Clone)]
pub enum CombatEvent {
    Whoosh { fast: bool },
    Weave,
    JetEngine,
    CutIn { fighter: FighterConfig, title: &'static str, duration: f32 },
    SpeedLines { duration: f32 },
    Cancel { fighter: &'static str, from: MoveId, to: MoveId },
    CancelWeave { fighter: &'static str, from: MoveId },
    WeaveCancel { fighter: &'static str, to: MoveId, slipped: bool },
    Slip { x: f32, y: f32, defender: &'static str, avoided: MoveId },
    Block { x: f32, y: f32, dir: f32, attacker: &'static str, is_player_atk: bool, mv: MoveId, chip: i32, adv_f: i32 },
    GuardCrush { x: f32, y: f32, dir: f32, attacker: &'static str, is_player_atk: bool, mv: MoveId, adv_f: i32 },
    Armored { x: f32, y: f32, dir: f32, attacker: &'static str, is_player_atk: bool, mv: MoveId, dmg: i32, adv_f: i32 },
    Hit {
        x: f32, y: f32, dir: f32, attacker: &'static str, is_player_atk: bool,
        mv: MoveId, dmg: i32, combo: u32, adv_f: i32,
        is_counter: bool, is_punish: bool,
    },
    Down { fighter_is_player: bool, name: &'static str, knockdowns: u32 },
    RopeBounce { x: f32, y: f32 },
    CrossCounter { x: f32, y: f32 },
    Feint { x: f32, y: f32, fighter: &'static str },
    SpiritStep { x: f32, y: f32, fighter: &'static str },
    Stagger { x: f32, y: f32 },
    PivotRoll { x: f32, y: f32 },
    PivotCrush { x: f32, y: f32 },
    WhipCrack,
    TraitProc { x: f32, y: f32, label: &'static str, fighter_id: FighterId },
    FootStep { x: f32, y: f32, dir: f32, is_back: bool, is_player: bool },
    Whiff { x: f32, y: f32, dir: f32, #[allow(dead_code)] is_body: bool },
}

#[derive(Clone)]
pub struct Fighter {
    pub config: FighterConfig,
    pub is_player: bool,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub facing: f32,

    pub max_hp: f32,
    pub hp: f32,
    pub hp_trail: f32,
    pub hp_trail_delay: f32,
    pub max_stamina: f32,
    pub stamina: f32,
    pub spirit: f32,

    pub state: FighterState,
    pub state_timer: f32,
    pub anim_time: f32,
    pub walk_cycle: f32,
    pub walk_dir: i8,
    pub last_step_half: i32,

    pub current_move: Option<MoveId>,
    pub move_phase: MovePhase,
    pub move_timer: f32,
    pub move_hit_applied: bool,
    pub connect_result: ConnectResult,
    pub dempsey_hit_timer: f32,

    pub weave_cooldown: f32,
    pub invuln_timer: f32,
    pub weave_dir: f32,
    pub weave_slipped: bool,
    pub weave_is_pivot: bool,
    pub weave_elapsed: f32,
    pub weave_origin_side: f32,
    pub weave_origin_x: f32,
    pub dizzy_stunned: bool,

    pub combo_taken: u32,
    pub combo_display: u32,
    pub combo_display_timer: f32,

    pub knockdowns: u32,
    pub down_recover_progress: f32,
    pub flash_timer: f32,
    pub guard_flash_timer: f32,
    pub cancel_flash_timer: f32,
    pub hit_vibrate: f32,
    pub stamina_regen_delay: f32,
    pub cut_in_cooldown: f32,
    pub guard_crushed: bool,
    pub guard_low: bool,
    pub engine_rev_timer: f32,
    pub flicker_chain: u8,
    pub armor_hits_left: u8,
    pub guard_just_timer: f32,
    pub guard_just_cd: f32,
    pub reverse_cancel_used: bool,
    pub last_hit_rope_bounced: bool,
    pub rope_bounced_this_combo: bool,

    pub frame_history: Vec<FrameTickTag>,
    pub stats: MatchStats,
}

impl Fighter {
    pub fn new(config: FighterConfig, start_x: f32, facing: f32, is_player: bool) -> Self {
        Self {
            config,
            is_player,
            x: start_x,
            y: RING_FLOOR_Y,
            vx: 0.0,
            facing,
            max_hp: config.max_hp,
            hp: config.max_hp,
            hp_trail: config.max_hp,
            hp_trail_delay: 0.0,
            max_stamina: config.max_stamina,
            stamina: config.max_stamina,
            spirit: 0.0,
            state: FighterState::Idle,
            state_timer: 0.0,
            anim_time: 0.0,
            walk_cycle: 0.0,
            walk_dir: 0,
            last_step_half: 0,
            current_move: None,
            move_phase: MovePhase::None,
            move_timer: 0.0,
            move_hit_applied: false,
            connect_result: ConnectResult::None,
            dempsey_hit_timer: 0.0,
            weave_cooldown: 0.0,
            invuln_timer: 0.0,
            weave_dir: facing,
            weave_slipped: false,
            weave_is_pivot: false,
            weave_elapsed: 0.0,
            weave_origin_side: -facing,
            weave_origin_x: start_x,
            dizzy_stunned: false,
            combo_taken: 0,
            combo_display: 0,
            combo_display_timer: 0.0,
            knockdowns: 0,
            down_recover_progress: 0.0,
            flash_timer: 0.0,
            guard_flash_timer: 0.0,
            cancel_flash_timer: 0.0,
            hit_vibrate: 0.0,
            stamina_regen_delay: 0.0,
            cut_in_cooldown: 0.0,
            guard_crushed: false,
            guard_low: false,
            engine_rev_timer: 0.0,
            flicker_chain: 0,
            armor_hits_left: 0,
            guard_just_timer: 0.0,
            guard_just_cd: 0.0,
            reverse_cancel_used: false,
            last_hit_rope_bounced: false,
            rope_bounced_this_combo: false,
            frame_history: Vec::with_capacity(64),
            stats: MatchStats::default(),
        }
    }

    pub fn is_bloodlust(&self) -> bool {
        self.config.id == FighterId::Sendo && self.hp > 0.0 && self.hp <= self.max_hp * 0.40
    }

    pub fn active_trait_badge(&self) -> (&'static str, bool) {
        match self.config.id {
            FighterId::Ippo => {
                if self.engine_rev_timer > 0.0 {
                    ("ENGINE REV!!", true)
                } else {
                    ("PEEK-A-BOO", false)
                }
            }
            FighterId::Miyata => ("JOLT 1.65x", self.spirit >= 50.0),
            FighterId::Mashiba => {
                if self.flicker_chain >= 2 {
                    ("FLICKER CHAIN!!", true)
                } else {
                    ("FLICKER x3", false)
                }
            }
            FighterId::Sendo => {
                if self.is_bloodlust() {
                    ("TIGER BLOODLUST!!", true)
                } else {
                    ("GUARD CRUSH 1.5x", false)
                }
            }
            FighterId::Volg => {
                if self.guard_just_timer > 0.0 {
                    ("PRECISION!!", true)
                } else {
                    ("WHITE FANG TRAP", false)
                }
            }
            FighterId::Takamura => {
                if self.armor_hits_left > 0 {
                    ("2-HIT ARMOR!!", true)
                } else {
                    ("CHAMPION MIGHT", false)
                }
            }
        }
    }

    pub fn reset_for_round(&mut self, start_x: f32, facing: f32) {
        self.x = start_x;
        self.y = RING_FLOOR_Y;
        self.vx = 0.0;
        self.facing = facing;
        self.hp = (self.hp + self.max_hp * 0.25).min(self.max_hp);
        self.hp_trail = self.hp;
        self.hp_trail_delay = 0.0;
        self.stamina = self.max_stamina;
        self.state = FighterState::Idle;
        self.state_timer = 0.0;
        self.guard_crushed = false;
        self.guard_low = false;
        self.engine_rev_timer = 0.0;
        self.flicker_chain = 0;
        self.armor_hits_left = 0;
        self.guard_just_timer = 0.0;
        self.guard_just_cd = 0.0;
        self.reverse_cancel_used = false;
        self.last_hit_rope_bounced = false;
        self.rope_bounced_this_combo = false;
        self.weave_slipped = false;
        self.weave_is_pivot = false;
        self.weave_elapsed = 0.0;
        self.weave_origin_side = -self.facing;
        self.weave_origin_x = self.x;
        self.dizzy_stunned = false;
        self.current_move = None;
        self.move_phase = MovePhase::None;
        self.connect_result = ConnectResult::None;
        self.invuln_timer = 0.0;
        self.weave_cooldown = 0.0;
        self.flash_timer = 0.0;
        self.combo_taken = 0;
    }

    pub fn can_act(&self) -> bool {
        matches!(self.state, FighterState::Idle | FighterState::Walk | FighterState::Guard)
    }

    pub fn is_guarding(&self) -> bool {
        matches!(self.state, FighterState::Guard | FighterState::Blockstun)
    }

    pub fn is_invulnerable(&self) -> bool {
        self.invuln_timer > 0.0 || self.state == FighterState::Down
    }

    pub fn can_cancel_into(&self, next: MoveId) -> bool {
        if self.state != FighterState::Attack || self.connect_result == ConnectResult::None {
            return false;
        }
        let Some(cur) = self.current_move else { return false };
        let mv = get_move(cur);
        if !mv.cancels_into.contains(&next) {
            return false;
        }
        // Mashiba's Reaper Flicker Chain: up to 3 consecutive Flickers!
        if matches!(cur, MoveId::FlickerJab | MoveId::LowFlicker)
            && matches!(next, MoveId::FlickerJab | MoveId::LowFlicker)
            && self.flicker_chain >= 3
        {
            return false;
        }
        // Standard 2-hit Light Hit-Confirm Chain (Jab -> Jab/BodyJab, capped at 2 lights!)
        if matches!(cur, MoveId::Jab | MoveId::BodyJab)
            && matches!(next, MoveId::Jab | MoveId::BodyJab)
            && self.flicker_chain >= 2
        {
            return false;
        }
        // Asymmetric character cancel guardrails (prevents infinites & keeps each boxer unique!):
        if cur == MoveId::Clinch && next == MoveId::HawkBody && self.config.id != FighterId::Takamura {
            return false;
        }
        if cur == MoveId::Smash && next == MoveId::TigerBody && (!self.last_hit_rope_bounced || self.reverse_cancel_used) {
            return false;
        }
        if matches!(
            (cur, next),
            (MoveId::Gazelle, MoveId::Liver)
                | (MoveId::JoltCounter, MoveId::BodyCounter)
                | (MoveId::WhiteFang, MoveId::BodyJab)
        ) && self.reverse_cancel_used
        {
            return false;
        }
        if self.connect_result == ConnectResult::Block {
            // Never allow canceling into Supers on block (prevents inescapable traps)
            if next.is_super() || !mv.cancel_on_block {
                return false;
            }
            // Mashiba's Flickers only cancel into Flickers on block (heavies are hit-confirm only)
            if matches!(cur, MoveId::FlickerJab | MoveId::LowFlicker)
                && !matches!(next, MoveId::FlickerJab | MoveId::LowFlicker)
            {
                return false;
            }
            // Volg's WhiteFang only reverse-beats into BodyJab on block
            if cur == MoveId::WhiteFang && next != MoveId::BodyJab {
                return false;
            }
        }
        matches!(self.move_phase, MovePhase::Active | MovePhase::Recovery)
    }

    pub fn can_cancel_weave(&self) -> bool {
        if self.state != FighterState::Attack || self.connect_result == ConnectResult::None {
            return false;
        }
        let Some(cur) = self.current_move else { return false };
        let mv = get_move(cur);
        // Guardrail 1: Heavy / Liver weave-cancels are HIT-ONLY (blocked heavies stay punishable!)
        if self.connect_result == ConnectResult::Block && mv.hit_type != HitType::Light {
            return false;
        }
        mv.can_cancel_weave && matches!(self.move_phase, MovePhase::Active | MovePhase::Recovery)
    }

    pub fn can_cancel_from_weave(&self) -> bool {
        if self.state != FighterState::Weave || self.weave_is_pivot {
            return false;
        }
        let dur_f = self.config.weave_dur_f;
        let cancel_start = if self.weave_slipped { 4.0 } else { 6.5 };
        let max_rem = (dur_f - cancel_start).max(3.0) * FRAME;
        self.state_timer <= max_rem
    }

    /// Chain a second Weave press after 0.10s (before weave ends) into a Super Weave:
    /// Doubles weave distance, passes through opponent to swap sides, strike-invulnerable,
    /// but hard-countered by Grab (Clinch) with a massive AOE catch throw + 3s dizzy stun!
    pub fn start_super_weave(&mut self, events: &mut Vec<CombatEvent>) -> bool {
        let cost = 18.0;
        if self.state != FighterState::Weave
            || self.weave_is_pivot
            || self.weave_elapsed < 0.10
            || self.stamina < cost
        {
            return false;
        }
        self.weave_is_pivot = true;
        self.state_timer = (self.config.weave_dur_f * 1.5).max(22.0) * FRAME;
        self.invuln_timer = (self.state_timer - 4.0 * FRAME).max(12.0 * FRAME);
        self.weave_cooldown = 32.0 * FRAME;
        self.stamina = (self.stamina - cost).max(0.0);
        self.stamina_regen_delay = 0.50;
        let is_forward = self.weave_dir * self.facing > 0.0;
        let base_burst = if is_forward {
            self.config.weave_fwd_burst
        } else {
            self.config.weave_back_burst
        };
        self.vx = self.weave_dir * (base_burst * 1.55);
        self.cancel_flash_timer = 0.20;
        events.push(CombatEvent::PivotRoll {
            x: self.x,
            y: self.y - 135.0,
        });
        events.push(CombatEvent::Weave);
        true
    }

    pub fn start_weave(&mut self, dir: f32, is_cancel: bool, events: &mut Vec<CombatEvent>) -> bool {
        // Heavy/Medium combo-extension weave-cancels:
        // If Spirit >= 25%, automatically performs a SPIRIT STEP (-25% Spirit, 0 Stamina!)
        // Otherwise falls back to standard 22 Stamina weave-cancel.
        let is_heavy_cancel = is_cancel
            && self
                .current_move
                .map(|m| get_move(m).hit_type != HitType::Light)
                .unwrap_or(false);
        let use_spirit_step = is_heavy_cancel && self.spirit >= 25.0;
        let cost = if use_spirit_step {
            0.0
        } else if is_heavy_cancel {
            22.0
        } else {
            12.0
        };
        if (!self.can_act() && !is_cancel) || self.weave_cooldown > 0.0 || self.stamina < cost {
            return false;
        }
        self.state = FighterState::Weave;
        self.weave_is_pivot = false;
        self.state_timer = self.config.weave_dur_f * FRAME;
        self.invuln_timer = if is_heavy_cancel {
            (self.config.weave_invuln_f * 0.5).max(5.0) * FRAME
        } else {
            self.config.weave_invuln_f * FRAME
        };
        self.weave_cooldown = (self.config.weave_dur_f + 11.0) * FRAME;
        self.weave_dir = if dir != 0.0 { dir } else { self.facing };
        self.weave_slipped = false;
        self.weave_is_pivot = false;
        self.weave_elapsed = 0.0;
        self.current_move = None;
        self.move_phase = MovePhase::None;
        self.connect_result = ConnectResult::None;
        self.flicker_chain = 0;
        self.armor_hits_left = 0;
        if use_spirit_step {
            self.spirit = (self.spirit - 25.0).max(0.0);
            self.cancel_flash_timer = 0.22;
            events.push(CombatEvent::SpiritStep {
                x: self.x,
                y: self.y - 135.0,
                fighter: self.config.short_name,
            });
        } else {
            self.stamina = (self.stamina - cost).max(0.0);
            self.stamina_regen_delay = if is_heavy_cancel { 0.45 } else { 0.35 };
        }
        let is_forward = self.weave_dir * self.facing > 0.0;
        let base_burst = if is_forward {
            self.config.weave_fwd_burst
        } else {
            self.config.weave_back_burst
        };
        // Ippo's Engine Rev boosts forward Peek-a-Boo step-in speed by +18%!
        let engine_mult = if is_forward && self.engine_rev_timer > 0.0 { 1.18 } else { 1.0 };
        let spirit_mult = if use_spirit_step { 1.12 } else { 1.0 };
        let burst = base_burst * if is_heavy_cancel { 1.08 } else { 1.0 } * engine_mult * spirit_mult;
        self.vx = self.weave_dir * burst;
        events.push(CombatEvent::Weave);
        true
    }

    pub fn start_move(&mut self, move_id: MoveId, is_cancel: bool, events: &mut Vec<CombatEvent>) -> bool {
        if !self.can_act() && !is_cancel {
            return false;
        }
        let mv = get_move(move_id);

        if move_id.is_super() {
            if self.spirit < 100.0 {
                return false;
            }
            self.spirit = 0.0;
            if move_id.is_barrage() {
                events.push(CombatEvent::JetEngine);
            } else {
                events.push(CombatEvent::Whoosh { fast: false });
            }
            events.push(CombatEvent::CutIn { fighter: self.config, title: mv.name, duration: 0.62 });
            events.push(CombatEvent::SpeedLines { duration: if move_id.is_barrage() { 1.75 } else { 0.85 } });
        } else {
            if self.stamina < 5.0 {
                return false;
            }
            self.stamina = (self.stamina - mv.stamina_cost).max(0.0);
            self.stamina_regen_delay = 0.40;
            if matches!(move_id, MoveId::FlickerJab | MoveId::LowFlicker) {
                events.push(CombatEvent::WhipCrack);
            } else {
                events.push(CombatEvent::Whoosh { fast: matches!(move_id, MoveId::Jab | MoveId::BodyJab) });
            }
            if mv.cut_in && self.cut_in_cooldown <= 0.0 {
                self.cut_in_cooldown = 6.0;
                events.push(CombatEvent::CutIn { fighter: self.config, title: mv.name, duration: 0.46 });
            }
        }

        // Light chain tracking (Mashiba 3x Flicker, all other boxers 2x Jab/BodyJab hit-confirm!)
        if matches!(move_id, MoveId::FlickerJab | MoveId::LowFlicker | MoveId::Jab | MoveId::BodyJab) {
            self.flicker_chain = if is_cancel { self.flicker_chain.saturating_add(1) } else { 1 };
        } else {
            self.flicker_chain = 0;
        }

        // Takamura Champion Might: 2-hit armor on ChampCross!
        self.armor_hits_left = if mv.light_armor {
            if self.config.id == FighterId::Takamura && move_id == MoveId::ChampCross {
                2
            } else {
                1
            }
        } else {
            0
        };

        // Sendo Tiger Bloodlust (<40% HP): Smash startup is 2 frames faster!
        let mut startup_s = mv.startup();
        if self.is_bloodlust() && matches!(move_id, MoveId::Smash | MoveId::TigerSmash) {
            startup_s = (startup_s - 2.0 * FRAME).max(4.0 * FRAME);
        }

        self.state = FighterState::Attack;
        self.current_move = Some(move_id);
        self.move_phase = MovePhase::Startup;
        self.move_timer = startup_s;
        self.move_hit_applied = false;
        self.connect_result = ConnectResult::None;
        self.last_hit_rope_bounced = false;
        self.dempsey_hit_timer = 0.0;
        if !move_id.is_barrage() {
            self.stats.thrown += 1;
        }
        true
    }

    pub fn clamp_to_ring(&mut self) {
        self.x = self.x.clamp(RING_LEFT, RING_RIGHT);
    }

    fn record_frame_tick(&mut self) {
        let tag = match self.state {
            FighterState::Attack => match self.move_phase {
                MovePhase::Startup => FrameTickTag::Startup,
                MovePhase::Active => FrameTickTag::Active,
                _ => FrameTickTag::Recovery,
            },
            FighterState::Hitstun => FrameTickTag::Hitstun,
            FighterState::Blockstun => FrameTickTag::Blockstun,
            FighterState::Weave => FrameTickTag::Weave,
            _ => FrameTickTag::Idle,
        };
        self.frame_history.push(tag);
        if self.frame_history.len() > 48 {
            self.frame_history.remove(0);
        }
    }

    pub fn tick_timers(&mut self, dt: f32, opp_x: f32) {
        self.anim_time += dt;
        self.weave_cooldown = (self.weave_cooldown - dt).max(0.0);
        self.invuln_timer = (self.invuln_timer - dt).max(0.0);
        self.flash_timer = (self.flash_timer - dt).max(0.0);
        self.guard_flash_timer = (self.guard_flash_timer - dt).max(0.0);
        self.cancel_flash_timer = (self.cancel_flash_timer - dt).max(0.0);
        self.stamina_regen_delay = (self.stamina_regen_delay - dt).max(0.0);
        self.cut_in_cooldown = (self.cut_in_cooldown - dt).max(0.0);
        self.engine_rev_timer = (self.engine_rev_timer - dt).max(0.0);
        self.guard_just_timer = (self.guard_just_timer - dt).max(0.0);
        self.guard_just_cd = (self.guard_just_cd - dt).max(0.0);
        self.hit_vibrate = (self.hit_vibrate - dt * 28.0).max(0.0);

        if self.hp_trail_delay > 0.0 {
            self.hp_trail_delay = (self.hp_trail_delay - dt).max(0.0);
        } else if self.hp_trail > self.hp {
            self.hp_trail = (self.hp_trail - self.max_hp * 0.72 * dt).max(self.hp);
        } else {
            self.hp_trail = self.hp;
        }

        if self.combo_display_timer > 0.0 {
            self.combo_display_timer = (self.combo_display_timer - dt).max(0.0);
            if self.combo_display_timer == 0.0 {
                self.combo_display = 0;
            }
        }

        if !matches!(
            self.state,
            FighterState::Down | FighterState::Hitstun | FighterState::Blockstun | FighterState::Weave
        ) {
            self.facing = if opp_x >= self.x { 1.0 } else { -1.0 };
        }

        if self.stamina_regen_delay <= 0.0
            && !matches!(self.state, FighterState::Attack | FighterState::Down)
        {
            let base_rate = if self.is_guarding() { 11.0 } else { 26.0 };
            let rate = base_rate * self.config.stamina_regen_mult;
            self.stamina = (self.stamina + rate * dt).min(self.max_stamina);
        }

        self.record_frame_tick();
    }
}

pub fn apply_pushback(defender: &mut Fighter, attacker: &mut Fighter, amount: f32) {
    let at_left = defender.x <= RING_LEFT + 8.0 && attacker.facing < 0.0;
    let at_right = defender.x >= RING_RIGHT - 8.0 && attacker.facing > 0.0;
    if at_left || at_right {
        attacker.vx = -attacker.facing * amount * 0.9;
        defender.vx = 0.0;
    } else {
        defender.vx = attacker.facing * amount;
    }
}

pub fn resolve_body_collision(a: &mut Fighter, b: &mut Fighter, prev_side: f32) {
    let a_pass = a.state == FighterState::Weave && a.weave_is_pivot && a.state_timer > 4.0 * FRAME;
    let b_pass = b.state == FighterState::Weave && b.weave_is_pivot && b.state_timer > 4.0 * FRAME;
    if a.state == FighterState::Down || b.state == FighterState::Down || a_pass || b_pass {
        a.clamp_to_ring();
        b.clamp_to_ring();
        return;
    }
    let min_sep = 70.0;
    let signed = (a.x - b.x) * prev_side;
    if signed < min_sep {
        let overlap = min_sep - signed;
        a.x += prev_side * (overlap * 0.5);
        b.x -= prev_side * (overlap * 0.5);
    }
    a.clamp_to_ring();
    b.clamp_to_ring();
    // If one fighter is pinned against a corner rope, push the other out to full min_sep
    let post_signed = (a.x - b.x) * prev_side;
    if post_signed < min_sep {
        if b.x <= RING_LEFT + 0.5 || b.x >= RING_RIGHT - 0.5 {
            a.x = (b.x + prev_side * min_sep).clamp(RING_LEFT, RING_RIGHT);
        } else {
            b.x = (a.x - prev_side * min_sep).clamp(RING_LEFT, RING_RIGHT);
        }
    }
}

pub fn step_fighter(
    f: &mut Fighter,
    opp: &mut Fighter,
    dt: f32,
    input: Option<FighterInput>,
    consumed: &mut (bool, bool, bool), // (attack, weave, dempsey)
    events: &mut Vec<CombatEvent>,
) {
    f.tick_timers(dt, opp.x);
    let prev_side = if f.x < opp.x {
        -1.0
    } else if f.x > opp.x {
        1.0
    } else if f.facing >= 0.0 {
        -1.0
    } else {
        1.0
    };

    match f.state {
        FighterState::Down => {
            f.vx *= 0.05_f32.powf(dt);
            f.x += f.vx * dt;
            f.clamp_to_ring();
            return;
        }
        FighterState::Victory => {
            f.vx = 0.0;
            return;
        }
        FighterState::Hitstun => {
            f.state_timer -= dt;
            f.vx *= 0.02_f32.powf(dt);
            f.x += f.vx * dt;
            let eff_side = if opp.dizzy_stunned && opp.state == FighterState::Hitstun {
                if f.x >= opp.x { 1.0 } else { -1.0 }
            } else {
                prev_side
            };
            resolve_body_collision(f, opp, eff_side);
            if f.state_timer <= 0.0 {
                f.state = FighterState::Idle;
                f.combo_taken = 0;
                f.guard_crushed = false;
                f.dizzy_stunned = false;
                f.rope_bounced_this_combo = false;
                f.vx = 0.0;
            }
            return;
        }
        FighterState::Blockstun => {
            f.state_timer -= dt;
            f.vx *= 0.03_f32.powf(dt);
            f.x += f.vx * dt;
            let eff_side = if opp.dizzy_stunned && opp.state == FighterState::Hitstun {
                if f.x >= opp.x { 1.0 } else { -1.0 }
            } else {
                prev_side
            };
            resolve_body_collision(f, opp, eff_side);
            if f.state_timer <= 0.0 {
                if let Some(i) = input {
                    if i.guard {
                        f.state = FighterState::Guard;
                        f.guard_low = i.down;
                    } else {
                        f.state = FighterState::Idle;
                        f.guard_low = false;
                    }
                } else {
                    f.state = FighterState::Idle;
                    f.guard_low = false;
                }
                f.vx = 0.0;
            }
            return;
        }
        FighterState::Weave => {
            if !f.weave_is_pivot {
                f.weave_elapsed += dt;
                if let Some(inp) = input {
                    if inp.weave && f.start_super_weave(events) {
                        consumed.1 = true;
                        return;
                    }
                }
            }
            if f.can_cancel_from_weave() {
                if let Some(inp) = input {
                    let super_mv = f.config.id.super_move();
                    let cancel_mv = if inp.dempsey && f.spirit >= 100.0 {
                        Some((super_mv, true))
                    } else {
                        inp.attack.map(|a| (a, false))
                    };
                    if let Some((next_mv, is_dempsey)) = cancel_mv {
                        let slipped = f.weave_slipped;
                        let forward_weave = f.weave_dir * f.facing > 0.0;
                        let saved_vx = f.vx;
                        if f.start_move(next_mv, true, events) {
                            // Drop invulnerability immediately so you can't throw invincible punches
                            f.invuln_timer = 0.0;
                            f.weave_slipped = false;
                            // Carry forward step-in momentum; kill momentum on back-weave cancel
                            f.vx = if forward_weave { saved_vx * 0.45 } else { 0.0 };
                            f.cancel_flash_timer = if slipped { 0.18 } else { 0.13 };
                            if is_dempsey {
                                consumed.2 = true;
                            } else {
                                consumed.0 = true;
                            }
                            events.push(CombatEvent::WeaveCancel {
                                fighter: f.config.short_name,
                                to: next_mv,
                                slipped,
                            });
                            return;
                        }
                    }
                }
            }

            f.state_timer -= dt;
            f.vx *= if f.weave_is_pivot { 0.10_f32.powf(dt) } else { 0.14_f32.powf(dt) };
            f.x += f.vx * dt;
            if f.weave_is_pivot && f.state_timer > 4.0 * FRAME {
                // Super Weave passes through opponent to swap sides if it reaches the other side!
                f.clamp_to_ring();
            } else if f.weave_is_pivot {
                // On recovery end, separate cleanly on whichever side was reached
                let new_side = if f.x >= opp.x { 1.0 } else { -1.0 };
                resolve_body_collision(f, opp, new_side);
            } else {
                resolve_body_collision(f, opp, prev_side);
            }
            if f.state_timer <= 0.0 {
                f.state = FighterState::Idle;
                f.weave_slipped = false;
                f.weave_is_pivot = false;
                f.weave_elapsed = 0.0;
                f.vx = 0.0;
            }
            return;
        }
        FighterState::Attack => {
            if let Some(inp) = input {
                let super_mv = f.config.id.super_move();
                if inp.dempsey && f.spirit >= 100.0 && f.can_cancel_into(super_mv) {
                    let from = f.current_move.unwrap();
                    if f.start_move(super_mv, true, events) {
                        f.cancel_flash_timer = 0.16;
                        consumed.2 = true;
                        events.push(CombatEvent::Cancel { fighter: f.config.short_name, from, to: super_mv });
                        return;
                    }
                }
                if let Some(next_atk) = inp.attack {
                    if f.can_cancel_into(next_atk) {
                        let from = f.current_move.unwrap();
                        let is_rev = matches!(
                            (from, next_atk),
                            (MoveId::Gazelle, MoveId::Liver)
                                | (MoveId::JoltCounter, MoveId::BodyCounter)
                                | (MoveId::Smash, MoveId::TigerBody)
                                | (MoveId::WhiteFang, MoveId::BodyJab)
                        );
                        if f.start_move(next_atk, true, events) {
                            if is_rev {
                                f.reverse_cancel_used = true;
                            }
                            f.cancel_flash_timer = 0.14;
                            consumed.0 = true;
                            events.push(CombatEvent::Cancel { fighter: f.config.short_name, from, to: next_atk });
                            return;
                        }
                    }
                }
                if inp.weave && f.can_cancel_weave() {
                    let from = f.current_move.unwrap();
                    let was_spirit_step = get_move(from).hit_type != HitType::Light && f.spirit >= 25.0;
                    let wdir = if inp.move_x != 0 { inp.move_x as f32 } else { f.facing };
                    if f.start_weave(wdir, true, events) {
                        f.weave_origin_side = prev_side;
                        f.weave_origin_x = f.x;
                        f.cancel_flash_timer = if was_spirit_step { 0.22 } else { 0.12 };
                        if was_spirit_step && opp.state == FighterState::Hitstun {
                            // Spirit Step adds +4f bonus hitstun for expressive combo routes & resets!
                            opp.state_timer += 4.0 * FRAME;
                        }
                        consumed.1 = true;
                        events.push(CombatEvent::CancelWeave { fighter: f.config.short_name, from });
                        return;
                    }
                }
                // Boxing Feint: press Guard during frames 2..=7 of any Medium/Heavy startup!
                if inp.guard && f.move_phase == MovePhase::Startup {
                    let cur_id = f.current_move.unwrap();
                    let mv = get_move(cur_id);
                    let elapsed = mv.startup() - f.move_timer;
                    if !cur_id.is_super()
                        && mv.hit_type != HitType::Light
                        && elapsed >= 2.0 * FRAME
                        && elapsed <= 7.0 * FRAME
                        && f.stamina >= 6.0
                    {
                        f.stamina = (f.stamina - 6.0).max(0.0);
                        f.move_phase = MovePhase::Recovery;
                        f.move_timer = 6.0 * FRAME;
                        f.move_hit_applied = true;
                        f.armor_hits_left = 0;
                        f.cancel_flash_timer = 0.14;
                        f.vx = -f.facing * 55.0;
                        events.push(CombatEvent::Feint {
                            x: f.x,
                            y: f.y - 165.0,
                            fighter: f.config.short_name,
                        });
                        return;
                    }
                }
            }

            let cur_id = f.current_move.unwrap();
            let mv = get_move(cur_id);
            f.move_timer -= dt;

            match f.move_phase {
                MovePhase::Startup => {
                    f.vx *= 0.05_f32.powf(dt);
                    if f.move_timer <= 0.0 {
                        f.move_phase = MovePhase::Active;
                        f.move_timer = mv.active();
                        f.vx = f.facing * mv.lunge * 6.0;
                    }
                }
                MovePhase::Active => {
                    if cur_id.is_barrage() {
                        let dist = (opp.x - f.x).abs();
                        let min_keep = if cur_id == MoveId::ReaperBarrage { 115.0 } else { 78.0 };
                        let adv_spd = if cur_id == MoveId::ReaperBarrage { 165.0 } else { 230.0 };
                        f.vx = if dist > min_keep { f.facing * adv_spd } else { f.facing * 45.0 };
                        f.dempsey_hit_timer -= dt;
                        if f.dempsey_hit_timer <= 0.0 {
                            f.dempsey_hit_timer = if cur_id == MoveId::ReaperBarrage { 0.17 } else { 0.21 };
                            f.stats.thrown += 1;
                            events.push(CombatEvent::Whoosh { fast: true });
                            try_apply_hit(f, opp, cur_id, events);
                        }
                    } else {
                        f.vx *= 0.04_f32.powf(dt);
                        if !f.move_hit_applied && try_apply_hit(f, opp, cur_id, events) {
                            f.move_hit_applied = true;
                        }
                    }

                    if f.move_timer <= 0.0 {
                        if !cur_id.is_barrage() && !f.move_hit_applied {
                            events.push(CombatEvent::Whiff {
                                x: f.x + f.facing * (mv.range - 26.0).max(40.0),
                                y: f.y - if mv.is_body { 105.0 } else { 148.0 },
                                dir: f.facing,
                                is_body: mv.is_body,
                            });
                        }
                        f.move_phase = MovePhase::Recovery;
                        f.move_timer = mv.recovery();
                    }
                }
                MovePhase::Recovery => {
                    f.vx *= 0.04_f32.powf(dt);
                    if f.move_timer <= 0.0 {
                        f.state = FighterState::Idle;
                        f.current_move = None;
                        f.move_phase = MovePhase::None;
                        f.connect_result = ConnectResult::None;
                        f.flicker_chain = 0;
                        f.armor_hits_left = 0;
                        f.reverse_cancel_used = false;
                        f.vx = 0.0;
                    }
                }
                MovePhase::None => {}
            }

            f.x += f.vx * dt;
            let eff_side = if opp.dizzy_stunned && opp.state == FighterState::Hitstun {
                if f.x >= opp.x { 1.0 } else { -1.0 }
            } else {
                prev_side
            };
            resolve_body_collision(f, opp, eff_side);
            return;
        }
        FighterState::Idle | FighterState::Walk | FighterState::Guard => {}
    }

    // Controllable states
    if let Some(inp) = input {
        let super_mv = f.config.id.super_move();
        if inp.dempsey && f.spirit >= 100.0 && f.start_move(super_mv, false, events) {
            consumed.2 = true;
            return;
        }
        if inp.weave {
            let wdir = if inp.move_x != 0 { inp.move_x as f32 } else { f.facing };
            if f.start_weave(wdir, false, events) {
                f.weave_origin_side = prev_side;
                f.weave_origin_x = f.x;
                consumed.1 = true;
                return;
            }
        }
        if let Some(atk) = inp.attack {
            if f.start_move(atk, false, events) {
                consumed.0 = true;
                return;
            }
        }
        if inp.guard {
            if f.state != FighterState::Guard && f.guard_just_cd <= 0.0 {
                // 6-frame Precision Guard window with 0.45s cooldown (prevents guard-mashing!)
                f.guard_just_timer = 6.0 * FRAME;
                f.guard_just_cd = 0.45;
            }
            f.state = FighterState::Guard;
            f.guard_low = inp.down;
            f.vx *= 0.001_f32.powf(dt);
        } else if inp.move_x != 0 {
            f.guard_low = false;
            f.state = FighterState::Walk;
            let is_forward = (inp.move_x as f32) == f.facing;
            f.walk_dir = if is_forward { 1 } else { -1 };
            let factor = if is_forward { 1.0 } else { 0.78 };
            let target_vx = (inp.move_x as f32) * f.config.speed * factor;
            let blend = 1.0 - (-26.0 * dt).exp();
            f.vx += (target_vx - f.vx) * blend;

            let cycle_speed = if is_forward { 11.5 } else { 10.2 };
            f.walk_cycle += dt * cycle_speed;
            let half = (f.walk_cycle / std::f32::consts::PI).floor() as i32;
            if half != f.last_step_half {
                f.last_step_half = half;
                let foot_off = if half % 2 == 0 { 22.0 } else { -22.0 } * f.facing;
                events.push(CombatEvent::FootStep {
                    x: f.x + foot_off,
                    y: f.y + 4.0,
                    dir: -(inp.move_x as f32),
                    is_back: !is_forward,
                    is_player: f.is_player,
                });
            }
        } else {
            f.state = FighterState::Idle;
            f.guard_low = false;
            f.walk_dir = 0;
            f.vx *= 0.0005_f32.powf(dt);
            if f.vx.abs() < 4.0 {
                f.vx = 0.0;
            }
        }
    }

    f.x += f.vx * dt;
    resolve_body_collision(f, opp, prev_side);
}

/// Extended limb/stance hurtbox during active & recovery frames so long-range
/// pokes (especially Mashiba's Flicker Jab & Chopping Right) can be cleanly counter-hit / whiff-punished.
pub fn hurtbox_extension(defender: &Fighter) -> f32 {
    let body_bonus = if defender.config.id == FighterId::Takamura { 10.0 } else { 0.0 };
    if defender.state == FighterState::Attack
        && matches!(defender.move_phase, MovePhase::Active | MovePhase::Recovery)
    {
        body_bonus + match defender.current_move {
            Some(MoveId::FlickerJab) => 28.0,
            Some(MoveId::LowFlicker | MoveId::ReaperBarrage) => 24.0,
            Some(MoveId::ChoppingRight) => 22.0,
            Some(MoveId::RedLightning) => 18.0,
            Some(MoveId::JoltCounter | MoveId::Gazelle | MoveId::Smash | MoveId::TigerSmash | MoveId::ChampCross) => 16.0,
            Some(MoveId::WhipUpper | MoveId::WolfUpper | MoveId::WhiteFang) => 14.0,
            _ => 10.0,
        }
    } else {
        body_bonus
    }
}

fn try_apply_hit(
    attacker: &mut Fighter,
    defender: &mut Fighter,
    move_id: MoveId,
    events: &mut Vec<CombatEvent>,
) -> bool {
    if defender.state == FighterState::Down {
        return false;
    }
    let mv = get_move(move_id);
    let dx = (defender.x - attacker.x) * attacker.facing;
    let effective_range = mv.range + hurtbox_extension(defender);
    let is_clinch_vs_super_weave =
        move_id == MoveId::Clinch && defender.state == FighterState::Weave && defender.weave_is_pivot;
    let in_range = if is_clinch_vs_super_weave {
        // Giga AOE anti-Super-Weave grab radius (covers front & behind if they crossed over!)
        (defender.x - attacker.x).abs() <= 230.0
    } else {
        dx >= -10.0 && dx <= effective_range
    };
    if !in_range {
        return false;
    }

    // Grab (Clinch) hard-counters Super Weave: throws them back where they came from + 3s dizzy stun!
    if is_clinch_vs_super_weave {
        defender.weave_is_pivot = false;
        defender.weave_slipped = false;
        defender.weave_elapsed = 0.0;
        defender.invuln_timer = 0.0;
        let origin_side = if defender.weave_origin_side != 0.0 {
            defender.weave_origin_side
        } else {
            -attacker.facing
        };
        let target_x = defender.weave_origin_x.clamp(RING_LEFT, RING_RIGHT);
        let start_x = (attacker.x + origin_side * 74.0).clamp(RING_LEFT, RING_RIGHT);
        defender.x = start_x;
        // Exact Hitstun friction integral: total slide = vx / ln(50) ~= vx / 3.912 -> lands right at weave_origin_x!
        let need_dx = target_x - start_x;
        let throw_vx = if need_dx * origin_side > 0.0 {
            let exact = (need_dx * 3.95).abs().max(380.0).min(1500.0);
            origin_side * exact
        } else {
            origin_side * 380.0
        };
        defender.vx = throw_vx;
        attacker.facing = origin_side;
        defender.facing = -origin_side;
        defender.state = FighterState::Hitstun;
        defender.state_timer = 3.0;
        defender.dizzy_stunned = true;
        defender.combo_taken = 0;
        defender.stamina = (defender.stamina - 25.0).max(0.0);
        defender.hit_vibrate = 12.0;
        defender.flash_timer = 0.28;
        attacker.connect_result = ConnectResult::Hit;
        attacker.spirit = (attacker.spirit + 15.0).min(100.0);
        attacker.stats.counters += 1;
        events.push(CombatEvent::PivotCrush {
            x: defender.x,
            y: defender.y - 165.0,
        });
        return true;
    }

    // Invulnerable weave slip! (Punches whiff, but Clinch beats Normal Weave at normal range!)
    if defender.is_invulnerable() {
        if move_id == MoveId::Clinch && defender.state == FighterState::Weave {
            defender.invuln_timer = 0.0;
        } else {
            if defender.state == FighterState::Weave {
                defender.weave_slipped = true;
                defender.spirit = (defender.spirit + 15.0).min(100.0);
                defender.stats.weaves += 1;
                events.push(CombatEvent::Slip {
                    x: defender.x,
                    y: defender.y - 180.0,
                    defender: defender.config.short_name,
                    avoided: move_id,
                });
                // Ippo Trait: Peek-a-Boo Engine Rev on clean weave slip!
                if defender.config.id == FighterId::Ippo {
                    defender.engine_rev_timer = 3.2;
                    events.push(CombatEvent::TraitProc {
                        x: defender.x,
                        y: defender.y - 210.0,
                        label: "ENGINE REV!!",
                        fighter_id: FighterId::Ippo,
                    });
                }
            }
            return true;
        }
    }

    // Check Smash / ChampCross light-armor BEFORE counter flag!
    let armored_through = defender.armor_hits_left > 0
        && defender.state == FighterState::Attack
        && defender.move_phase == MovePhase::Startup
        && mv.hit_type == HitType::Light;
    if armored_through {
        defender.armor_hits_left = defender.armor_hits_left.saturating_sub(1);
    }

    let is_counter = !armored_through
        && defender.state == FighterState::Attack
        && matches!(defender.move_phase, MovePhase::Startup | MovePhase::Active)
        && !defender.current_move.map(|m| m.is_barrage()).unwrap_or(false);

    let is_punish = !armored_through
        && defender.state == FighterState::Attack
        && defender.move_phase == MovePhase::Recovery
        && !defender.current_move.map(|m| m.is_barrage()).unwrap_or(false);

    // High Guard vs. Body Guard vs. Unblockable Clinch mixup check!
    // Supers are blockable (matching their height), but deal massive guard/chip damage!
    let is_blocked = if !defender.is_guarding() {
        false
    } else {
        match mv.height {
            MoveHeight::Mid => true,
            MoveHeight::Body => defender.guard_low,      // Beats High Guard!
            MoveHeight::Overhead => !defender.guard_low, // Beats Body Guard!
            MoveHeight::Clinch => false,                 // Beats BOTH Guards!
        }
    };
    let peeled_guard = mv.height == MoveHeight::Clinch && defender.is_guarding();
    let low_stamina_pen = if attacker.stamina <= 0.0 { 0.65 } else { 1.0 };

    let atk_rem_f = ((if attacker.move_phase == MovePhase::Active {
        attacker.move_timer + mv.recovery()
    } else {
        attacker.move_timer
    }) * FPS)
        .round() as i32;

    if is_blocked {
        attacker.connect_result = ConnectResult::Block;

        // Volg Trait: Precision Guard (blocking within 6f of raising guard)
        let precision_guard = defender.config.id == FighterId::Volg && defender.guard_just_timer > 0.0;
        if precision_guard {
            defender.guard_just_timer = 0.0;
            defender.stamina = (defender.stamina + 18.0).min(defender.max_stamina);
            defender.spirit = (defender.spirit + 14.0).min(100.0);
            defender.guard_flash_timer = 0.22;
            defender.state = FighterState::Blockstun;
            let red_blockstun_f = (mv.blockstun_f - 4).max(4);
            defender.state_timer = red_blockstun_f as f32 * FRAME;
            apply_pushback(defender, attacker, mv.knockback * 1.6);
            events.push(CombatEvent::TraitProc {
                x: defender.x,
                y: defender.y - 195.0,
                label: "PRECISION GUARD!!",
                fighter_id: FighterId::Volg,
            });
            events.push(CombatEvent::Block {
                x: defender.x - defender.facing * 22.0,
                y: defender.y - 135.0,
                dir: attacker.facing,
                attacker: attacker.config.short_name,
                is_player_atk: attacker.is_player,
                mv: move_id,
                chip: 0,
                adv_f: red_blockstun_f - atk_rem_f,
            });
            return true;
        }

        // Sendo Trait: 1.5x Guard Crush & boosted chip on heavies
        let sendo_heavy = attacker.config.id == FighterId::Sendo && mv.hit_type != HitType::Light;
        let mashiba_flicker = attacker.config.id == FighterId::Mashiba
            && matches!(move_id, MoveId::FlickerJab | MoveId::LowFlicker);
        let guard_dmg_mult = if sendo_heavy { 1.5 } else { 1.0 };
        let bonus_guard_dmg = if mashiba_flicker { 2.5 } else { 0.0 };
        let mut chip = (mv.guard_damage * 0.35 * low_stamina_pen * if sendo_heavy { 1.6 } else { 1.0 })
            .round()
            .max(1.0);
        if sendo_heavy {
            chip = chip.max(3.0);
        }
        defender.hp = (defender.hp - chip).max(1.0);
        defender.hp_trail_delay = defender.hp_trail_delay.max(0.25);
        defender.stamina = (defender.stamina - (mv.guard_damage * 1.05 * guard_dmg_mult + bonus_guard_dmg)).max(0.0);
        defender.guard_flash_timer = 0.14;
        defender.hit_vibrate = 3.5;

        if defender.stamina <= 0.0 {
            attacker.connect_result = ConnectResult::Hit;
            defender.stamina = (defender.max_stamina * 0.35).round();
            defender.state = FighterState::Hitstun;
            defender.guard_crushed = true;
            defender.state_timer = 30.0 * FRAME;
            apply_pushback(defender, attacker, mv.knockback * 2.1);
            defender.flash_timer = 0.22;
            defender.hit_vibrate = 7.0;
            attacker.spirit = (attacker.spirit + 16.0).min(100.0);
            events.push(CombatEvent::GuardCrush {
                x: defender.x - defender.facing * 18.0,
                y: defender.y - 135.0,
                dir: attacker.facing,
                attacker: attacker.config.short_name,
                is_player_atk: attacker.is_player,
                mv: move_id,
                adv_f: 30 - atk_rem_f,
            });
            return true;
        }

        defender.state = FighterState::Blockstun;
        defender.state_timer = mv.blockstun();
        // Ippo Peek-a-Boo takes less block pushback; Mashiba Flicker pushes foes farther away!
        let mut push_mult = 2.5;
        if defender.config.id == FighterId::Ippo {
            push_mult *= 0.68;
        }
        if mashiba_flicker {
            push_mult *= 1.35;
        }
        apply_pushback(defender, attacker, mv.knockback * push_mult);
        defender.spirit = (defender.spirit + 6.0).min(100.0);
        attacker.spirit = (attacker.spirit + 3.0).min(100.0);
        events.push(CombatEvent::Block {
            x: defender.x - defender.facing * 22.0,
            y: defender.y - 135.0,
            dir: attacker.facing,
            attacker: attacker.config.short_name,
            is_player_atk: attacker.is_player,
            mv: move_id,
            chip: chip as i32,
            adv_f: mv.blockstun_f - atk_rem_f,
        });
        return true;
    }

    // Clean Hit / Counter / Punish / Armored
    attacker.connect_result = ConnectResult::Hit;
    if defender.state == FighterState::Hitstun && !defender.dizzy_stunned {
        defender.combo_taken += 1;
    } else {
        defender.combo_taken = 1;
    }
    defender.dizzy_stunned = false;
    if defender.combo_taken >= 2 {
        attacker.combo_display = defender.combo_taken;
        attacker.combo_display_timer = 1.4;
        attacker.stats.max_combo = attacker.stats.max_combo.max(defender.combo_taken);
    }

    let combo_scale = combo_scale_for(defender.combo_taken, move_id.is_super());
    let mut dmg = mv.damage * low_stamina_pen * combo_scale;
    // Ippo Engine Rev: +15% damage on heavy/super punches!
    if attacker.config.id == FighterId::Ippo && attacker.engine_rev_timer > 0.0 && mv.hit_type != HitType::Light {
        dmg *= 1.15;
    }
    // Sendo Tiger Bloodlust (<40% HP): +12% damage on all attacks!
    if attacker.is_bloodlust() {
        dmg *= 1.12;
    }
    let mut bonus_hitstun_f = 0;

    if armored_through {
        dmg = (dmg * 0.6).round().max(1.0);
        if defender.config.id == FighterId::Takamura {
            events.push(CombatEvent::TraitProc {
                x: defender.x,
                y: defender.y - 195.0,
                label: "CHAMP ARMOR!!",
                fighter_id: FighterId::Takamura,
            });
        }
    } else if is_counter {
        let mult = if attacker.config.id == FighterId::Miyata {
            1.65
        } else if mv.hit_type == HitType::Counter {
            1.60
        } else {
            1.45
        };
        dmg = (dmg * mult).round();
        bonus_hitstun_f = if mv.hit_type == HitType::Counter || attacker.config.id == FighterId::Miyata {
            8
        } else {
            6
        };
        attacker.stats.counters += 1;
        // Miyata Trait: Lightning Jolt refunds +14 Stamina & +12 Spirit on Counter!
        if attacker.config.id == FighterId::Miyata {
            attacker.stamina = (attacker.stamina + 14.0).min(attacker.max_stamina);
            attacker.spirit = (attacker.spirit + 12.0).min(100.0);
            events.push(CombatEvent::TraitProc {
                x: attacker.x,
                y: attacker.y - 195.0,
                label: "LIGHTNING JOLT!!",
                fighter_id: FighterId::Miyata,
            });
        }
    } else if is_punish {
        dmg = (dmg * 1.25).round();
        bonus_hitstun_f = 4;
        attacker.stats.punishes += 1;
    } else {
        dmg = dmg.round().max(1.0);
    }

    defender.hp = (defender.hp - dmg).max(0.0);
    defender.hp_trail_delay = 0.42;
    defender.hit_vibrate = if armored_through {
        2.5
    } else if is_counter {
        7.5
    } else if mv.hit_type == HitType::Heavy {
        5.5
    } else {
        3.0
    };
    attacker.stats.landed += 1;
    attacker.spirit = (attacker.spirit
        + mv.spirit_gain
        + if is_counter { 12.0 } else if is_punish { 8.0 } else { 0.0 })
    .min(100.0);
    defender.spirit = (defender.spirit + 6.0).min(100.0);
    defender.flash_timer = if armored_through { 0.08 } else if is_counter { 0.20 } else { 0.12 };

    let heavy_stagger = is_counter && !armored_through && mv.hit_type != HitType::Light && !move_id.is_barrage();
    if heavy_stagger {
        bonus_hitstun_f += 8;
        defender.hit_vibrate = 10.0;
        events.push(CombatEvent::Stagger {
            x: defender.x,
            y: defender.y - 175.0,
        });
    }

    let mut rope_bounced = false;
    if !armored_through {
        let at_left = defender.x <= RING_LEFT + 28.0 && attacker.facing < 0.0;
        let at_right = defender.x >= RING_RIGHT - 28.0 && attacker.facing > 0.0;
        if (at_left || at_right)
            && move_id == attacker.config.id.heavy_move()
            && !defender.rope_bounced_this_combo
        {
            // Iconic Hajime no Ippo Rope Bounce (once per combo, Heavy-only, gentle rebound for smooth follow-up!)
            defender.vx = -attacker.facing * 85.0;
            attacker.vx = 0.0;
            rope_bounced = true;
            defender.rope_bounced_this_combo = true;
            attacker.last_hit_rope_bounced = true;
            events.push(CombatEvent::RopeBounce {
                x: defender.x,
                y: defender.y - 140.0,
            });
        } else {
            let clinch_mult = if attacker.config.id == FighterId::Takamura && move_id == MoveId::Clinch {
                3.2
            } else if heavy_stagger {
                // Keep staggered opponent close for cash-out OR reset mixup!
                2.4
            } else if is_counter {
                4.8
            } else {
                3.4
            };
            apply_pushback(defender, attacker, mv.knockback * clinch_mult);
        }
    }

    if is_counter && defender.move_phase == MovePhase::Active {
        events.push(CombatEvent::CrossCounter {
            x: (attacker.x + defender.x) * 0.5,
            y: defender.y - 150.0,
        });
    }

    let total_hitstun_f = mv.hitstun_f
        + bonus_hitstun_f
        + if peeled_guard { 6 } else { 0 }
        + if rope_bounced { 10 } else { 0 };
    if !armored_through && !defender.current_move.map(|m| m.is_barrage()).unwrap_or(false) {
        defender.state = FighterState::Hitstun;
        defender.state_timer = total_hitstun_f as f32 * FRAME;
        defender.current_move = None;
        defender.move_phase = MovePhase::None;
        defender.connect_result = ConnectResult::None;
    }

    let adv_f = if armored_through { -atk_rem_f } else { total_hitstun_f - atk_rem_f };
    let hit_x = defender.x - defender.facing * 14.0;
    let hit_y = if mv.is_body { defender.y - 102.0 } else { defender.y - 152.0 };

    if armored_through {
        events.push(CombatEvent::Armored {
            x: hit_x,
            y: hit_y,
            dir: attacker.facing,
            attacker: attacker.config.short_name,
            is_player_atk: attacker.is_player,
            mv: move_id,
            dmg: dmg as i32,
            adv_f,
        });
    } else {
        events.push(CombatEvent::Hit {
            x: hit_x,
            y: hit_y,
            dir: attacker.facing,
            attacker: attacker.config.short_name,
            is_player_atk: attacker.is_player,
            mv: move_id,
            dmg: dmg as i32,
            combo: defender.combo_taken,
            adv_f,
            is_counter,
            is_punish,
        });
    }

    if defender.hp <= 0.0 {
        defender.state = FighterState::Down;
        defender.knockdowns += 1;
        defender.current_move = None;
        defender.move_phase = MovePhase::None;
        defender.connect_result = ConnectResult::None;
        defender.combo_taken = 0;
        defender.vx = attacker.facing * 260.0;
        defender.down_recover_progress = 0.0;
        events.push(CombatEvent::Down {
            fighter_is_player: defender.is_player,
            name: defender.config.short_name,
            knockdowns: defender.knockdowns,
        });
    }

    true
}
