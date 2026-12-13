#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod audio;
mod data;
mod debuglog;
mod fighter;
mod input;
mod netcode;
mod replay;
mod sim;
mod sprites;
mod updater;

use ai::{Difficulty, RivalAI};
use audio::AudioEngine;
use data::{
    fighter_config_by_id, get_move, FighterConfig, FighterId, HitType, MoveHeight, MoveId,
    StageId, ALL_FIGHTER_IDS, FRAME, OPPONENTS, PLAYER_CONFIG, VIRTUAL_H, VIRTUAL_W,
};
use debuglog::{DebugLogger, MatchResultLog};
use fighter::{
    combo_scale_for, hurtbox_extension, step_fighter, CombatEvent, Fighter, FighterInput,
    FighterState, FrameTickTag, MovePhase,
};
use input::{
    action_index, key_to_icon_key, key_to_str, pad_to_icon_key, pad_to_label_for, ActionId,
    ControllerBrand, InputManager, ALL_ACTIONS,
};
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use netcode::RollbackSession;
use replay::{list_saved_replays, ReplayData, ReplayEntry, ReplayPlayer, ReplayRecorder};
use sim::SimEvent;
use sprites::{Pose, SpriteBank};
use updater::{AutoUpdater, UpdateState, CURRENT_VERSION};

const PAPER: Color = Color::new(0.96, 0.94, 0.89, 1.0);
const INK: Color = Color::new(0.06, 0.06, 0.08, 1.0);
const CRIMSON: Color = Color::new(0.85, 0.15, 0.15, 1.0);
const GOLD: Color = Color::new(0.96, 0.62, 0.04, 1.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DummyMode {
    Stand,
    GuardHigh,
    GuardBody,
    GuardAfterHit,
    RandomBlock,
    SuperWeaveReversal,
    CpuNormal,
    CpuHard,
}

impl DummyMode {
    fn next(self) -> Self {
        match self {
            DummyMode::Stand => DummyMode::GuardHigh,
            DummyMode::GuardHigh => DummyMode::GuardBody,
            DummyMode::GuardBody => DummyMode::GuardAfterHit,
            DummyMode::GuardAfterHit => DummyMode::RandomBlock,
            DummyMode::RandomBlock => DummyMode::SuperWeaveReversal,
            DummyMode::SuperWeaveReversal => DummyMode::CpuNormal,
            DummyMode::CpuNormal => DummyMode::CpuHard,
            DummyMode::CpuHard => DummyMode::Stand,
        }
    }

    fn label(self) -> &'static str {
        match self {
            DummyMode::Stand => "STAND",
            DummyMode::GuardHigh => "GUARD HIGH",
            DummyMode::GuardBody => "GUARD BODY",
            DummyMode::GuardAfterHit => "GUARD AFTER HIT",
            DummyMode::RandomBlock => "RANDOM BLOCK",
            DummyMode::SuperWeaveReversal => "SUPER WEAVE REV",
            DummyMode::CpuNormal => "CPU NORMAL",
            DummyMode::CpuHard => "CPU HARD",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TrialStep {
    Move(MoveId),
    SpiritStep,
}

#[allow(dead_code)]
impl TrialStep {
    fn short_label(self) -> &'static str {
        match self {
            TrialStep::SpiritStep => "SPIRIT STEP",
            TrialStep::Move(MoveId::Jab) => "JAB",
            TrialStep::Move(MoveId::BodyJab) => "BODY JAB",
            TrialStep::Move(MoveId::Clinch) => "CLINCH",
            TrialStep::Move(MoveId::FlickerJab) => "FLICKER",
            TrialStep::Move(MoveId::LowFlicker) => "LOW FLICK",
            TrialStep::Move(MoveId::Liver) => "LIVER",
            TrialStep::Move(MoveId::BodyCounter) => "BODY CTR",
            TrialStep::Move(MoveId::WhipUpper) => "WHIP UP",
            TrialStep::Move(MoveId::TigerBody) => "TIGER BDY",
            TrialStep::Move(MoveId::WolfUpper) => "WOLF UP",
            TrialStep::Move(MoveId::HawkBody) => "CHAMP BDY",
            TrialStep::Move(MoveId::Gazelle) => "GAZELLE",
            TrialStep::Move(MoveId::JoltCounter) => "JOLT CTR",
            TrialStep::Move(MoveId::ChoppingRight) => "CHOP R",
            TrialStep::Move(MoveId::Smash) => "SMASH",
            TrialStep::Move(MoveId::WhiteFang) => "W. FANG",
            TrialStep::Move(MoveId::ChampCross) => "CHAMP X",
            TrialStep::Move(MoveId::Dempsey) => "DEMPSEY",
            TrialStep::Move(MoveId::RedLightning) => "RED LGT",
            TrialStep::Move(MoveId::ReaperBarrage) => "REAPER",
            TrialStep::Move(MoveId::TigerSmash) => "T. SMASH",
            TrialStep::Move(MoveId::HienFang) => "HIEN FANG",
            TrialStep::Move(MoveId::BeetleUpper) => "CHAMP UP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Title,
    Select,
    Trials,
    Online,
    Intro,
    Fighting,
    Pause,
    MoveList,
    Settings,
    Result,
    Replays,
}

struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    color: Color,
    life: f32,
    max_life: f32,
}

struct ImpactStar {
    x: f32,
    y: f32,
    radius: f32,
    rot: f32,
    color: Color,
    life: f32,
    max_life: f32,
}

struct Popup {
    x: f32,
    y: f32,
    vy: f32,
    jp_text: String,
    sub_text: String,
    color: Color,
    scale: f32,
    life: f32,
    max_life: f32,
}

struct CutIn {
    fighter: FighterConfig,
    title: &'static str,
    timer: f32,
    max_timer: f32,
}

struct FrameInfo {
    name: &'static str,
    s: i32,
    a: i32,
    r: i32,
    outcome: &'static str,
    adv_f: i32,
}

struct DownState {
    active: bool,
    player_is_down: bool,
    count: u32,
    count_timer: f32,
    ai_rise_at: u32,
}

struct GameApp {
    screen: Screen,
    prev_screen_before_settings: Screen,
    tournament_mode: bool,
    training_mode: bool,
    tutorial_mode: bool,
    tutorial_step: usize,
    tutorial_progress: u32,
    tutorial_clear_timer: f32,
    tutorial_jab_timer: f32,
    trial_mode: bool,
    trial_char_idx: usize,
    trial_variant_idx: usize,
    trial_step_idx: usize,
    trial_cleared: [[bool; 2]; 6],
    trial_clear_timer: f32,
    trial_demo_active: bool,
    trial_demo_idx: usize,
    trial_demo_done_timer: f32,
    local_2p_mode: bool,
    dummy_mode: DummyMode,
    training_auto_spirit: bool,
    training_idle_timer: f32,
    training_combo_dmg: i32,
    training_combo_hits: u32,
    training_last_hit_dmg: i32,
    training_last_scale_pct: i32,
    dummy_was_hit: bool,
    dummy_rand_guard: bool,
    dummy_rand_rolled: bool,
    dummy_sw_timer: f32,
    dummy_recording: bool,
    dummy_playing: bool,
    dummy_recorded: Vec<u16>,
    dummy_play_idx: usize,
    set_p1_wins: u32,
    set_p2_wins: u32,
    input_history: Vec<(String, u32)>,
    prev_screen_before_movelist: Screen,
    difficulty: Difficulty,

    // Online Rollback Netcode
    net_session: Option<RollbackSession>,
    online_join_addr: String,
    online_port: u16,
    online_delay: u32,
    online_editing_addr: bool,
    online_status: String,

    // GitHub Auto-Updater
    updater: AutoUpdater,
    update_btn_idx: usize,
    bout_index: usize,
    player_id: FighterId,
    opponent_id: FighterId,
    select_step: u8, // 0 = pick your boxer, 1 = pick opponent
    tournament_roster: Vec<FighterId>,
    stage: StageId,

    player: Fighter,
    opponent: Fighter,
    ai: RivalAI,

    round: u32,
    round_timer: f32,
    sim_time: f32,
    accumulator: f32,

    // Game-feel FX
    hitstop: f32,
    shake: f32,
    time_scale: f32,
    slow_mo_timer: f32,
    invert_timer: f32,
    speed_lines_timer: f32,
    cam_x: f32,
    cam_zoom: f32,
    cam_punch_zoom: f32,
    cam_punch_timer: f32,
    rope_impulse: f32,
    rope_phase: f32,

    particles: Vec<Particle>,
    impact_stars: Vec<ImpactStar>,
    popups: Vec<Popup>,
    jp_font: Option<Font>,
    jp_font_big: Option<Font>,
    cut_in: Option<CutIn>,
    banner_text: String,
    banner_color: Color,
    banner_timer: f32,

    down: DownState,
    resume_timer: f32, // Short READY... BOX! reset pause after a knockdown rise!
    show_frame_data: bool,
    last_frame_info: Option<FrameInfo>,

    // Result summary
    last_player_won: bool,
    last_reason: String,
    result_delay: f32,

    // Menu navigation state
    menu_idx: usize,
    settings_row: usize,
    settings_col: usize, // 0 = keyboard, 1 = controller
    listening_rebind: Option<(usize, usize)>, // (action_idx, col)
    status_toast: Option<(String, f32)>,
    last_mouse_pos: (f32, f32),

    sprites: SpriteBank,
    audio: AudioEngine,
    input: InputManager,
    logger: DebugLogger,

    // Deterministic Frame-Input Replay System
    replay_recorder: ReplayRecorder,
    replay_player: Option<ReplayPlayer>,
    saved_replays: Vec<ReplayEntry>,
    pending_mash_tick: bool,
}

impl GameApp {
    fn new() -> Self {
        let sprites = SpriteBank::load_all();
        let mut audio = AudioEngine::new();
        let input = InputManager::new();
        audio.muted = input.settings.muted;
        audio.set_bgm_muted(input.settings.bgm_muted);

        let opp_cfg = OPPONENTS[0];
        let player = Fighter::new(PLAYER_CONFIG, 380.0, 1.0, true);
        let opponent = Fighter::new(opp_cfg, 720.0, -1.0, false);
        let ai = RivalAI::new(opp_cfg.id, opp_cfg.ai_profile.unwrap(), Difficulty::Normal);
        let (jp_font, jp_font_big) = Self::load_jp_fonts();

        Self {
            screen: Screen::Title,
            prev_screen_before_settings: Screen::Title,
            tournament_mode: true,
            training_mode: false,
            tutorial_mode: false,
            tutorial_step: 0,
            tutorial_progress: 0,
            tutorial_clear_timer: 0.0,
            tutorial_jab_timer: 0.0,
            trial_mode: false,
            trial_char_idx: 0,
            trial_variant_idx: 0,
            trial_step_idx: 0,
            trial_cleared: [[false; 2]; 6],
            trial_clear_timer: 0.0,
            trial_demo_active: false,
            trial_demo_idx: 0,
            trial_demo_done_timer: 0.0,
            local_2p_mode: false,
            dummy_mode: DummyMode::GuardAfterHit,
            training_auto_spirit: true,
            training_idle_timer: 0.0,
            training_combo_dmg: 0,
            training_combo_hits: 0,
            training_last_hit_dmg: 0,
            training_last_scale_pct: 100,
            dummy_was_hit: false,
            dummy_rand_guard: false,
            dummy_rand_rolled: false,
            dummy_sw_timer: 0.7,
            dummy_recording: false,
            dummy_playing: false,
            dummy_recorded: Vec::new(),
            dummy_play_idx: 0,
            set_p1_wins: 0,
            set_p2_wins: 0,
            input_history: Vec::with_capacity(14),
            prev_screen_before_movelist: Screen::Pause,
            difficulty: Difficulty::Normal,
            net_session: None,
            online_join_addr: "127.0.0.1:7777".to_string(),
            online_port: 7777,
            online_delay: 2,
            online_editing_addr: false,
            online_status: String::new(),
            updater: AutoUpdater::check_on_launch(),
            update_btn_idx: 0,
            bout_index: 0,
            player_id: FighterId::Ippo,
            opponent_id: FighterId::Miyata,
            select_step: 0,
            tournament_roster: vec![FighterId::Miyata, FighterId::Mashiba, FighterId::Sendo],
            stage: StageId::KorakuenHall,
            player,
            opponent,
            ai,
            round: 1,
            round_timer: 45.0,
            sim_time: 0.0,
            accumulator: 0.0,
            hitstop: 0.0,
            shake: 0.0,
            time_scale: 1.0,
            slow_mo_timer: 0.0,
            invert_timer: 0.0,
            speed_lines_timer: 0.0,
            cam_x: VIRTUAL_W * 0.5,
            cam_zoom: 1.0,
            cam_punch_zoom: 1.0,
            cam_punch_timer: 0.0,
            rope_impulse: 0.0,
            rope_phase: 0.0,
            particles: Vec::new(),
            impact_stars: Vec::new(),
            popups: Vec::new(),
            jp_font,
            jp_font_big,
            cut_in: None,
            banner_text: String::new(),
            banner_color: CRIMSON,
            banner_timer: 0.0,
            down: DownState {
                active: false,
                player_is_down: false,
                count: 0,
                count_timer: 0.0,
                ai_rise_at: 5,
            },
            resume_timer: 0.0,
            show_frame_data: false,
            last_frame_info: None,
            last_player_won: false,
            last_reason: String::new(),
            result_delay: 0.0,
            menu_idx: 0,
            settings_row: 0,
            settings_col: 0,
            listening_rebind: None,
            status_toast: None,
            last_mouse_pos: (-1.0, -1.0),
            sprites,
            audio,
            input,
            logger: DebugLogger::new(),
            replay_recorder: ReplayRecorder::new(),
            replay_player: None,
            saved_replays: Vec::new(),
            pending_mash_tick: false,
        }
    }

    fn build_tournament_roster(&mut self) {
        self.tournament_roster = ALL_FIGHTER_IDS
            .iter()
            .copied()
            .filter(|&id| id != self.player_id)
            .collect();
        self.bout_index = 0;
        if let Some(&first_opp) = self.tournament_roster.first() {
            self.opponent_id = first_opp;
        }
    }

    fn bind_lbl(&self, act: ActionId) -> String {
        let idx = action_index(act);
        let k = &self.input.settings.keys[idx];
        match self.input.pad_brand {
            ControllerBrand::PlayStation => {
                let p = pad_to_label_for(&self.input.settings.pad[idx], ControllerBrand::PlayStation);
                format!("[{k}] / PS {p}")
            }
            ControllerBrand::Xbox => {
                let p = pad_to_label_for(&self.input.settings.pad[idx], ControllerBrand::Xbox);
                format!("[{k}] / Xbox {p}")
            }
            ControllerBrand::None => format!("[{k}]"),
        }
    }

    fn tutorial_primary_action(step: usize) -> Option<ActionId> {
        match step {
            0 | 1 => Some(ActionId::Jab),
            2 | 8 => Some(ActionId::Gazelle),
            4 | 7 => Some(ActionId::Weave),
            5 => Some(ActionId::Liver),
            6 => Some(ActionId::Guard),
            9 => Some(ActionId::Dempsey),
            _ => None,
        }
    }

    fn active_bind_short(&self, act: ActionId) -> String {
        let idx = action_index(act);
        match self.input.pad_brand {
            ControllerBrand::PlayStation => {
                pad_to_label_for(&self.input.settings.pad[idx], ControllerBrand::PlayStation).to_string()
            }
            ControllerBrand::Xbox => {
                pad_to_label_for(&self.input.settings.pad[idx], ControllerBrand::Xbox).to_string()
            }
            ControllerBrand::None => self.input.settings.keys[idx].clone(),
        }
    }

    fn draw_key_icon(&self, key_str: &str, x: f32, y: f32, size: f32) {
        let ik = key_to_icon_key(key_str);
        if let Some(tex) = self.sprites.get_key_prompt(ik) {
            draw_texture_ex(
                tex,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(size, size)),
                    ..Default::default()
                },
            );
        }
    }

    fn draw_action_icon(&self, act: ActionId, x: f32, y: f32, size: f32) {
        let idx = action_index(act);
        if self.input.pad_brand != ControllerBrand::None {
            self.draw_pad_icon(&self.input.settings.pad[idx], x, y, size);
        } else {
            self.draw_key_icon(&self.input.settings.keys[idx], x, y, size);
        }
    }

    fn trial_step_action(st: TrialStep) -> (bool, Option<ActionId>) {
        // Returns (needs_down_prefix, ActionId; None = Clinch)
        match st {
            TrialStep::SpiritStep => (false, Some(ActionId::Weave)),
            TrialStep::Move(MoveId::Jab | MoveId::FlickerJab) => (false, Some(ActionId::Jab)),
            TrialStep::Move(MoveId::BodyJab | MoveId::LowFlicker) => (true, Some(ActionId::Jab)),
            TrialStep::Move(MoveId::Clinch) => (false, None),
            TrialStep::Move(m) if m.is_super() => (false, Some(ActionId::Dempsey)),
            TrialStep::Move(
                MoveId::Liver
                | MoveId::BodyCounter
                | MoveId::WhipUpper
                | MoveId::TigerBody
                | MoveId::WolfUpper
                | MoveId::HawkBody,
            ) => (false, Some(ActionId::Liver)),
            TrialStep::Move(_) => (false, Some(ActionId::Gazelle)),
        }
    }

    fn trial_step_bind_label(&self, st: TrialStep) -> String {
        let (low, act_opt) = Self::trial_step_action(st);
        match act_opt {
            None => match self.input.pad_brand {
                ControllerBrand::PlayStation => "L1".to_string(),
                ControllerBrand::Xbox => "LB".to_string(),
                ControllerBrand::None => "G".to_string(),
            },
            Some(act) => {
                let b = self.active_bind_short(act);
                if low {
                    if self.input.pad_brand != ControllerBrand::None {
                        format!("Dn+{b}")
                    } else {
                        format!("S+{b}")
                    }
                } else {
                    b
                }
            }
        }
    }

    fn draw_trial_step_icon(&self, st: TrialStep, x: f32, y: f32, size: f32) {
        let (_low, act_opt) = Self::trial_step_action(st);
        match act_opt {
            None => {
                if self.input.pad_brand != ControllerBrand::None {
                    self.draw_pad_icon("LeftTrigger", x, y, size);
                } else {
                    self.draw_key_icon("G", x, y, size);
                }
            }
            Some(act) => self.draw_action_icon(act, x, y, size),
        }
    }

    fn trial_hint_dynamic(&self, steps: &[TrialStep]) -> String {
        steps
            .iter()
            .map(|&s| format!("[{}]", self.trial_step_bind_label(s)))
            .collect::<Vec<_>>()
            .join(" -> ")
    }

    fn draw_pad_icon(&self, pad_code: &str, x: f32, y: f32, size: f32) {
        if self.input.pad_brand == ControllerBrand::None {
            return;
        }
        let is_ps = self.input.pad_brand == ControllerBrand::PlayStation;
        if let Some(key) = pad_to_icon_key(pad_code) {
            if let Some(tex) = self.sprites.get_prompt(is_ps, key) {
                draw_texture_ex(
                    tex,
                    x,
                    y,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(size, size)),
                        ..Default::default()
                    },
                );
            }
        }
    }

    fn tutorial_controls_hint(&self, step: usize) -> String {
        let left = &self.input.settings.keys[action_index(ActionId::Left)];
        let right = &self.input.settings.keys[action_index(ActionId::Right)];
        let jab = self.bind_lbl(ActionId::Jab);
        let med = self.bind_lbl(ActionId::Liver);
        let hvy = self.bind_lbl(ActionId::Gazelle);
        let weave = self.bind_lbl(ActionId::Weave);
        let guard = self.bind_lbl(ActionId::Guard);
        let sup = self.bind_lbl(ActionId::Dempsey);
        let clinch = match self.input.pad_brand {
            ControllerBrand::PlayStation => "[G] / PS L1 or Square+Triangle".to_string(),
            ControllerBrand::Xbox => "[G] / Xbox LB or X+Y".to_string(),
            ControllerBrand::None => format!("[G] or {jab}+{med}"),
        };
        match step {
            0 => format!("Move: {left}/{right}  |  Jab: {jab}"),
            1 => format!("Body Jab: [S]+{jab}  or  Liver Blow: {med}"),
            2 => format!("Gazelle Punch: {hvy}"),
            3 => format!("Step close & press Clinch: {clinch}"),
            4 => format!("Weave: {weave} right as he punches"),
            5 => format!("Cancel on hit: {jab} -> {med} -> {hvy}"),
            6 => format!("Press {med} or {hvy}, then immediately Guard {guard}"),
            7 => format!("Hit {med} or {hvy}, then immediately Weave {weave}"),
            8 => format!("Hit cornered Miyata with Gazelle: {hvy}"),
            9 => format!("Press Super: {sup} and land the barrage!"),
            10 => format!("Corner escape: Weave {weave} forward -> press {weave} again after 0.10s!"),
            11 => format!("Wait for Miyata's Super Weave, then catch him with Clinch: {clinch}!"),
            _ => String::new(),
        }
    }

    fn tutorial_spec(step: usize) -> (&'static str, &'static str, &'static str, u32) {
        match step {
            0 => (
                "1/10: FOOTWORK & JAB",
                "Step into range and land 2 quick Jabs. Jabs are 5f fast and safe on block.",
                "Move: A/D  |  Jab: [J / X]",
                2,
            ),
            1 => (
                "2/10: BODY MIXUP (BEATS HIGH GUARD)",
                "Miyata is holding HIGH GUARD. Break through with 2 Body Blows!",
                "Body Jab: [S+J]  or  Liver Blow: [K / Y]",
                2,
            ),
            2 => (
                "3/10: OVERHEAD (BEATS BODY GUARD)",
                "Miyata is guarding his BODY. Crush low guard with an Overhead Heavy!",
                "Gazelle Punch: [L / B]",
                1,
            ),
            3 => (
                "4/10: CLINCH GUARD PEEL",
                "Clinch breaks BOTH High & Body Guard, leaving you +7f for a Jab follow-up!",
                "Step close & press Clinch: [G / LB / L+M]",
                1,
            ),
            4 => (
                "5/10: PEEK-A-BOO WEAVE SLIP",
                "Miyata is throwing Jabs! Weave right through a punch to SLIP & rev Ippo's Engine!",
                "Weave: [SPACE / A] right as he punches",
                1,
            ),
            5 => (
                "6/10: TARGET COMBO CANCEL",
                "Cancel moves on hit into a 3-hit combo: Jab -> Liver Blow -> Gazelle Punch!",
                "[J] -> [K] -> [L]   (or [X] -> [Y] -> [B])",
                1,
            ),
            6 => (
                "7/10: BOXING FEINT",
                "Press GUARD during Medium/Heavy startup to FAKE the punch and bait reactions!",
                "Press [K] or [L], then immediately [SHIFT / LT]",
                1,
            ),
            7 => (
                "8/10: SPIRIT STEP CANCEL (-25%)",
                "Weave-cancel a connected Heavy with >=25% Spirit for +4f stun & 0 Stamina cost!",
                "Hit [K] or [L], then immediately [SPACE / A]",
                1,
            ),
            8 => (
                "9/10: CORNER ROPE BOUNCE",
                "Heavy hits in the corner rebound foes off the ropes (+10f stun) for follow-ups!",
                "Hit cornered Miyata with Gazelle: [L / B]",
                1,
            ),
            9 => (
                "10/12: DEMPSEY ROLL SUPER",
                "At 100% Spirit, unleash your boxer's Super! (Blockable, massive guard crush)",
                "Press Super: [I / RT] and land the barrage!",
                1,
            ),
            10 => (
                "11/12: SUPER WEAVE (SIDE-SWITCH)",
                "Chain a 2nd Weave after 0.10s to pass through the opponent and escape the corner!",
                "Weave forward -> Weave again to swap sides!",
                1,
            ),
            11 => (
                "12/12: WEAVE CATCH (GRAB COUNTER)",
                "Grab (Clinch) hard-counters Super Weave with a huge AOE throw-back + 3s Dizzy Stun!",
                "Press Clinch when Miyata Super Weaves at you!",
                1,
            ),
            _ => ("GRADUATE!", "You mastered Kamogawa Gym!", "", 1),
        }
    }

    fn start_tutorial(&mut self) {
        self.tournament_mode = false;
        self.training_mode = true;
        self.tutorial_mode = true;
        self.local_2p_mode = false;
        self.net_session = None;
        self.stage = StageId::KamogawaGym;
        self.player_id = FighterId::Ippo;
        self.opponent_id = FighterId::Miyata;
        self.start_bout();
        self.setup_tutorial_lesson(0);
    }

    fn setup_tutorial_lesson(&mut self, step: usize) {
        self.tutorial_step = step;
        self.tutorial_progress = 0;
        self.tutorial_clear_timer = 0.0;
        self.tutorial_jab_timer = 0.75;
        self.dummy_recording = false;
        self.dummy_playing = false;
        self.dummy_was_hit = false;
        self.input.clear_buffer();

        if step >= 12 {
            self.audio.play_bell(3);
            self.trigger_banner("GYM GRADUATE!!", GOLD, 1.8);
            return;
        }

        let (px, ox) = if step == 8 {
            (780.0, 950.0) // Corner Rope Bounce setup!
        } else if step == 10 {
            (165.0, 265.0) // Cornered left — escape with Super Weave!
        } else if step == 11 {
            (540.0, 420.0) // Miyata Super Weaves through you — catch him with Clinch!
        } else if step == 3 || step == 4 {
            (465.0, 585.0) // Close range for Clinch & Weave Slip
        } else {
            (430.0, 620.0)
        };
        let (p_face, o_face) = if px <= ox { (1.0, -1.0) } else { (-1.0, 1.0) };
        self.player.reset_for_round(px, p_face);
        self.opponent.reset_for_round(ox, o_face);
        self.player.hp = self.player.max_hp;
        self.player.hp_trail = self.player.max_hp;
        self.opponent.hp = self.opponent.max_hp;
        self.opponent.hp_trail = self.opponent.max_hp;

        self.dummy_mode = match step {
            1 | 3 => DummyMode::GuardHigh,
            2 => DummyMode::GuardBody,
            11 => DummyMode::SuperWeaveReversal,
            _ => DummyMode::Stand,
        };
        self.dummy_sw_timer = 0.55;
        self.training_auto_spirit = step == 7 || step == 9;
        self.player.spirit = match step {
            7 => 75.0,
            9 => 100.0,
            _ => 0.0,
        };
        let (title, _, _, _) = Self::tutorial_spec(step);
        self.trigger_banner(title, GOLD, 1.05);
    }

    fn advance_tutorial(&mut self) {
        if !self.tutorial_mode || self.tutorial_clear_timer > 0.0 || self.tutorial_step >= 12 {
            return;
        }
        let (_, _, _, goal) = Self::tutorial_spec(self.tutorial_step);
        self.tutorial_progress = (self.tutorial_progress + 1).min(goal);
        if self.tutorial_progress >= goal {
            self.tutorial_clear_timer = 1.25;
            self.audio.play_bell(1);
            self.trigger_banner("LESSON CLEAR!!", GREEN, 1.15);
        } else {
            self.audio.play_trait_proc(true);
        }
    }

    fn check_tutorial_event(&mut self, ev: &CombatEvent) {
        if !self.tutorial_mode || self.tutorial_clear_timer > 0.0 || self.tutorial_step >= 12 {
            return;
        }
        let hit = match (self.tutorial_step, ev) {
            (0, CombatEvent::Hit { is_player_atk: true, mv: MoveId::Jab, .. }) => true,
            (1, CombatEvent::Hit { is_player_atk: true, mv, .. }) => get_move(*mv).height == MoveHeight::Body,
            (2, CombatEvent::Hit { is_player_atk: true, mv, .. }) => get_move(*mv).height == MoveHeight::Overhead,
            (3, CombatEvent::Hit { is_player_atk: true, mv: MoveId::Clinch, .. }) => true,
            (4, CombatEvent::Slip { defender, .. }) => *defender == self.player.config.short_name,
            (5, CombatEvent::Hit { is_player_atk: true, combo, .. }) => *combo >= 3,
            (6, CombatEvent::Feint { fighter, .. }) => *fighter == self.player.config.short_name,
            (7, CombatEvent::SpiritStep { fighter, .. }) => *fighter == self.player.config.short_name,
            (8, CombatEvent::RopeBounce { .. }) => true,
            (9, CombatEvent::Hit { is_player_atk: true, mv, .. }) => mv.is_super(),
            (10, CombatEvent::PivotRoll { .. }) => self.player.state == FighterState::Weave && self.player.weave_is_pivot,
            (11, CombatEvent::PivotCrush { .. }) => self.opponent.dizzy_stunned,
            _ => false,
        };
        if hit {
            self.advance_tutorial();
        }
    }

    fn trial_spec(fid: FighterId, variant: usize) -> (&'static str, &'static str, &'static [TrialStep]) {
        const IPPO_1: [TrialStep; 6] = [
            TrialStep::Move(MoveId::Liver),
            TrialStep::Move(MoveId::Gazelle),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::Liver),
            TrialStep::Move(MoveId::Gazelle),
            TrialStep::Move(MoveId::Dempsey),
        ];
        const IPPO_2: [TrialStep; 7] = [
            TrialStep::Move(MoveId::Gazelle),
            TrialStep::Move(MoveId::Liver),
            TrialStep::Move(MoveId::Gazelle),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::Liver),
            TrialStep::Move(MoveId::Gazelle),
            TrialStep::Move(MoveId::Dempsey),
        ];
        const MIYATA_1: [TrialStep; 6] = [
            TrialStep::Move(MoveId::Jab),
            TrialStep::Move(MoveId::JoltCounter),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::BodyCounter),
            TrialStep::Move(MoveId::JoltCounter),
            TrialStep::Move(MoveId::RedLightning),
        ];
        const MIYATA_2: [TrialStep; 7] = [
            TrialStep::Move(MoveId::JoltCounter),
            TrialStep::Move(MoveId::BodyCounter),
            TrialStep::Move(MoveId::JoltCounter),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::BodyCounter),
            TrialStep::Move(MoveId::JoltCounter),
            TrialStep::Move(MoveId::RedLightning),
        ];
        const MASHIBA_1: [TrialStep; 5] = [
            TrialStep::Move(MoveId::FlickerJab),
            TrialStep::Move(MoveId::LowFlicker),
            TrialStep::Move(MoveId::FlickerJab),
            TrialStep::Move(MoveId::ChoppingRight),
            TrialStep::Move(MoveId::ReaperBarrage),
        ];
        const MASHIBA_2: [TrialStep; 6] = [
            TrialStep::Move(MoveId::WhipUpper),
            TrialStep::Move(MoveId::ChoppingRight),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::WhipUpper),
            TrialStep::Move(MoveId::ChoppingRight),
            TrialStep::Move(MoveId::ReaperBarrage),
        ];
        const SENDO_1: [TrialStep; 5] = [
            TrialStep::Move(MoveId::TigerBody),
            TrialStep::Move(MoveId::Smash),
            TrialStep::Move(MoveId::TigerBody),
            TrialStep::Move(MoveId::Smash),
            TrialStep::Move(MoveId::TigerSmash),
        ];
        const SENDO_2: [TrialStep; 7] = [
            TrialStep::Move(MoveId::Smash),
            TrialStep::Move(MoveId::TigerBody),
            TrialStep::Move(MoveId::Smash),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::TigerBody),
            TrialStep::Move(MoveId::Smash),
            TrialStep::Move(MoveId::TigerSmash),
        ];
        const VOLG_1: [TrialStep; 6] = [
            TrialStep::Move(MoveId::BodyJab),
            TrialStep::Move(MoveId::WolfUpper),
            TrialStep::Move(MoveId::WhiteFang),
            TrialStep::Move(MoveId::BodyJab),
            TrialStep::Move(MoveId::WolfUpper),
            TrialStep::Move(MoveId::HienFang),
        ];
        const VOLG_2: [TrialStep; 9] = [
            TrialStep::Move(MoveId::WolfUpper),
            TrialStep::Move(MoveId::WhiteFang),
            TrialStep::Move(MoveId::BodyJab),
            TrialStep::Move(MoveId::WolfUpper),
            TrialStep::Move(MoveId::WhiteFang),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::WolfUpper),
            TrialStep::Move(MoveId::WhiteFang),
            TrialStep::Move(MoveId::HienFang),
        ];
        const TAKAMURA_1: [TrialStep; 6] = [
            TrialStep::Move(MoveId::Clinch),
            TrialStep::Move(MoveId::HawkBody),
            TrialStep::Move(MoveId::ChampCross),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::ChampCross),
            TrialStep::Move(MoveId::BeetleUpper),
        ];
        const TAKAMURA_2: [TrialStep; 5] = [
            TrialStep::Move(MoveId::ChampCross),
            TrialStep::SpiritStep,
            TrialStep::Move(MoveId::HawkBody),
            TrialStep::Move(MoveId::ChampCross),
            TrialStep::Move(MoveId::BeetleUpper),
        ];

        match (fid, variant % 2) {
            (FighterId::Ippo, 0) => ("T1: BODY/OVERHEAD BLENDER", "[K]->[L]->[SPACE]->[K]->[L]->[I]", &IPPO_1),
            (FighterId::Ippo, _) => ("T2: MAX PUNISH (~110 DMG)", "[L]->[K]->[L]->[SPACE]->[K]->[L]->[I]", &IPPO_2),
            (FighterId::Miyata, 0) => ("T1: SPEED-SKIP JOLT", "[J]->[L]->[SPACE]->[K]->[L]->[I]", &MIYATA_1),
            (FighterId::Miyata, _) => ("T2: MAX PUNISH (96 DMG)", "[L]->[K]->[L]->[SPACE]->[K]->[L]->[I]", &MIYATA_2),
            (FighterId::Mashiba, 0) => ("T1: HIGH/LOW REAPER WHIP", "[J]->[S+J]->[J]->[L]->[I]", &MASHIBA_1),
            (FighterId::Mashiba, _) => ("T2: MAX PUNISH (~100 DMG)", "[K]->[L]->[SPACE]->[K]->[L]->[I]", &MASHIBA_2),
            (FighterId::Sendo, 0) => ("T1: CORNER DOUBLE SMASH", "[K]->[L] (RB)->[K]->[L]->[I]", &SENDO_1),
            (FighterId::Sendo, _) => ("T2: MAX PUNISH (122 DMG)", "[L] (RB)->[K]->[L]->[SPACE]->[K]->[L]->[I]", &SENDO_2),
            (FighterId::Volg, 0) => ("T1: REVERSE-BEAT WHITE FANG", "[S+J]->[K]->[L]->[S+J]->[K]->[I]", &VOLG_1),
            (FighterId::Volg, _) => ("T2: TRIPLE WHITE FANG (~114)", "[K]->[L]->[S+J]->[K]->[L]->[SPACE]->[K]->[L]->[I]", &VOLG_2),
            (FighterId::Takamura, 0) => ("T1: CLINCH HEAVYWEIGHT NUKE", "[G]->[K]->[L]->[SPACE]->[L]->[I]", &TAKAMURA_1),
            (FighterId::Takamura, _) => ("T2: MAX PUNISH (106 DMG)", "[L]->[SPACE]->[K]->[L]->[I]", &TAKAMURA_2),
        }
    }

    fn start_combo_trial(&mut self, char_idx: usize, variant: usize) {
        self.tournament_mode = false;
        self.training_mode = true;
        self.tutorial_mode = false;
        self.trial_mode = true;
        self.local_2p_mode = false;
        self.net_session = None;
        self.stage = StageId::KamogawaGym;
        self.setup_trial_char(char_idx, variant);
    }

    fn setup_trial_char(&mut self, idx: usize, variant: usize) {
        let idx = idx % ALL_FIGHTER_IDS.len();
        let variant = variant % 2;
        self.trial_char_idx = idx;
        self.trial_variant_idx = variant;
        self.trial_step_idx = 0;
        self.trial_clear_timer = 0.0;
        self.trial_demo_active = false;
        self.trial_demo_idx = 0;
        self.trial_demo_done_timer = 0.0;
        self.dummy_recording = false;
        self.dummy_playing = false;
        self.dummy_was_hit = false;
        self.dummy_mode = DummyMode::Stand;
        self.training_auto_spirit = true;

        let fid = ALL_FIGHTER_IDS[idx];
        let opp_id = if fid == FighterId::Miyata { FighterId::Ippo } else { FighterId::Miyata };
        self.player_id = fid;
        self.opponent_id = opp_id;
        self.start_bout();

        let (px, ox) = match fid {
            FighterId::Sendo => (860.0, 975.0),
            FighterId::Takamura => (865.0, 940.0),
            FighterId::Mashiba => (740.0, 880.0),
            _ => (770.0, 875.0),
        };
        self.player.reset_for_round(px, 1.0);
        self.opponent.reset_for_round(ox, -1.0);
        self.player.hp = self.player.max_hp;
        self.player.hp_trail = self.player.max_hp;
        self.player.spirit = 100.0;
        self.opponent.hp = self.opponent.max_hp;
        self.opponent.hp_trail = self.opponent.max_hp;
        self.input.clear_buffer();

        let (title, _, _) = Self::trial_spec(fid, variant);
        self.trigger_banner(title, GOLD, 1.1);
    }

    fn start_trial_demo(&mut self) {
        self.setup_trial_char(self.trial_char_idx, self.trial_variant_idx);
        self.trial_demo_active = true;
        self.trial_demo_idx = 0;
        self.trial_demo_done_timer = 0.0;
        self.trigger_banner("EXAMPLE DEMO", Color::new(0.25, 0.85, 1.0, 1.0), 0.9);
    }

    fn sample_trial_demo_input(&self) -> FighterInput {
        let mut inp = FighterInput::default();
        if self.trial_demo_done_timer > 0.0 {
            return inp;
        }
        let fid = ALL_FIGHTER_IDS[self.trial_char_idx];
        let (_, _, steps) = Self::trial_spec(fid, self.trial_variant_idx);
        if self.trial_demo_idx >= steps.len() {
            return inp;
        }
        let step = steps[self.trial_demo_idx];
        let dist = (self.opponent.x - self.player.x).abs();
        let dir_to_opp: i8 = if self.opponent.x >= self.player.x { 1 } else { -1 };

        match step {
            TrialStep::SpiritStep => {
                if self.player.can_cancel_weave() && self.player.connect_result == crate::fighter::ConnectResult::Hit {
                    inp.weave = true;
                    inp.move_x = dir_to_opp;
                }
            }
            TrialStep::Move(m) => {
                let mv = get_move(m);
                if self.trial_demo_idx == 0 {
                    if self.player.can_act() {
                        if dist > mv.range - 8.0 {
                            inp.move_x = dir_to_opp;
                        } else if m.is_super() {
                            inp.dempsey = true;
                        } else {
                            inp.attack = Some(m);
                        }
                    }
                } else if self.player.state == FighterState::Weave {
                    if self.player.can_cancel_from_weave() {
                        if m.is_super() {
                            inp.dempsey = true;
                        } else {
                            inp.attack = Some(m);
                        }
                    }
                } else if self.player.state == FighterState::Attack
                    && self.player.connect_result == crate::fighter::ConnectResult::Hit
                {
                    if self.player.can_cancel_into(m) {
                        if m.is_super() {
                            inp.dempsey = true;
                        } else {
                            inp.attack = Some(m);
                        }
                    }
                } else if self.player.can_act() {
                    if m.is_super() {
                        inp.dempsey = true;
                    } else {
                        inp.attack = Some(m);
                    }
                }
            }
        }
        inp
    }

    fn check_trial_event(&mut self, ev: &CombatEvent) {
        if !self.trial_mode || self.trial_clear_timer > 0.0 || self.trial_demo_done_timer > 0.0 {
            return;
        }
        let fid = ALL_FIGHTER_IDS[self.trial_char_idx];
        let (_, _, steps) = Self::trial_spec(fid, self.trial_variant_idx);
        let cur_idx = if self.trial_demo_active { self.trial_demo_idx } else { self.trial_step_idx };
        if cur_idx >= steps.len() {
            return;
        }
        let expected = steps[cur_idx];
        let matched = match (expected, ev) {
            (TrialStep::Move(want), CombatEvent::Hit { is_player_atk: true, mv, .. }) => *mv == want,
            (TrialStep::SpiritStep, CombatEvent::SpiritStep { fighter, .. }) => {
                *fighter == self.player.config.short_name
            }
            _ => false,
        };
        if matched {
            if self.trial_demo_active {
                self.trial_demo_idx += 1;
                self.trial_step_idx = self.trial_demo_idx;
                if self.trial_demo_idx >= steps.len() {
                    self.trial_demo_done_timer = 1.65;
                    self.audio.play_trait_proc(true);
                } else {
                    self.audio.play_cancel();
                }
            } else {
                self.trial_step_idx += 1;
                if self.trial_step_idx >= steps.len() {
                    self.trial_cleared[self.trial_char_idx][self.trial_variant_idx] = true;
                    self.trial_clear_timer = 1.45;
                    self.audio.play_bell(2);
                    self.trigger_banner("COMBO TRIAL CLEAR!!", GREEN, 1.35);
                } else {
                    self.audio.play_cancel();
                }
            }
        }
    }

    fn reset_training_positions(&mut self) {
        self.input.clear_buffer();
        self.player.reset_for_round(390.0, 1.0);
        self.player.hp = self.player.max_hp;
        self.player.hp_trail = self.player.max_hp;
        self.player.stamina = self.player.max_stamina;
        self.player.spirit = if self.training_auto_spirit { 100.0 } else { 0.0 };
        self.player.knockdowns = 0;

        self.opponent.reset_for_round(710.0, -1.0);
        self.opponent.hp = self.opponent.max_hp;
        self.opponent.hp_trail = self.opponent.max_hp;
        self.opponent.stamina = self.opponent.max_stamina;
        self.opponent.spirit = 0.0;
        self.opponent.knockdowns = 0;

        self.training_idle_timer = 0.0;
        self.dummy_was_hit = false;
        self.particles.clear();
        self.impact_stars.clear();
        self.popups.clear();
        self.cut_in = None;
        self.down.active = false;
        self.resume_timer = 0.0;
        self.hitstop = 0.0;
        self.shake = 0.0;
    }

    fn cycle_dummy_mode(&mut self) {
        self.dummy_mode = self.dummy_mode.next();
        self.dummy_was_hit = false;
        if matches!(self.dummy_mode, DummyMode::CpuNormal | DummyMode::CpuHard) {
            let diff = if self.dummy_mode == DummyMode::CpuHard {
                Difficulty::Hard
            } else {
                Difficulty::Normal
            };
            let opp_cfg = fighter_config_by_id(self.opponent_id, false);
            self.ai = RivalAI::new(opp_cfg.id, opp_cfg.ai_profile.unwrap(), diff);
        }
    }

    fn enter_intro(&mut self) {
        self.audio.set_stage_bgm(match self.stage {
            StageId::KorakuenHall => 0,
            StageId::KamogawaGym => 1,
            StageId::OsakaArena => 2,
        });
        let p_cfg = fighter_config_by_id(self.player_id, true);
        let opp_cfg = fighter_config_by_id(self.opponent_id, false);
        self.player = Fighter::new(p_cfg, 360.0, 1.0, true);
        self.opponent = Fighter::new(opp_cfg, 740.0, -1.0, false);
        self.screen = Screen::Intro;
        self.menu_idx = 0;
    }

    fn start_bout(&mut self) {
        self.audio.set_stage_bgm(match self.stage {
            StageId::KorakuenHall => 0,
            StageId::KamogawaGym => 1,
            StageId::OsakaArena => 2,
        });
        let p_cfg = fighter_config_by_id(self.player_id, true);
        let mut opp_cfg = fighter_config_by_id(self.opponent_id, self.training_mode || self.local_2p_mode);
        let ai_diff = if self.training_mode {
            if self.dummy_mode == DummyMode::CpuHard {
                Difficulty::Hard
            } else {
                Difficulty::Normal
            }
        } else {
            self.difficulty
        };
        if !self.training_mode && !self.local_2p_mode && self.difficulty == Difficulty::Hard {
            opp_cfg.max_hp = (opp_cfg.max_hp * 1.22).round();
            opp_cfg.max_stamina = (opp_cfg.max_stamina * 1.15).round();
            opp_cfg.speed = (opp_cfg.speed * 1.08).round();
        }
        self.player = Fighter::new(p_cfg, if self.training_mode { 390.0 } else { 340.0 }, 1.0, true);
        self.opponent = Fighter::new(opp_cfg, if self.training_mode { 710.0 } else { 760.0 }, -1.0, false);
        self.ai = RivalAI::new(opp_cfg.id, opp_cfg.ai_profile.unwrap(), ai_diff);
        self.input_history.clear();
        if self.training_mode {
            self.show_frame_data = !self.tutorial_mode && !self.trial_mode;
            self.player.spirit = if self.training_auto_spirit { 100.0 } else { 0.0 };
            self.training_idle_timer = 0.0;
            self.training_combo_dmg = 0;
            self.training_combo_hits = 0;
            self.dummy_was_hit = false;
        } else {
            self.show_frame_data = false;
        }

        self.round = 1;
        self.round_timer = 45.0;
        self.hitstop = 0.0;
        self.shake = 0.0;
        self.time_scale = 1.0;
        self.slow_mo_timer = 0.0;
        self.invert_timer = 0.0;
        self.speed_lines_timer = 0.0;
        self.cam_x = VIRTUAL_W * 0.5;
        self.cam_zoom = 1.0;
        self.cam_punch_zoom = 1.0;
        self.cam_punch_timer = 0.0;
        self.particles.clear();
        self.impact_stars.clear();
        self.popups.clear();
        self.cut_in = None;
        self.down.active = false;
        self.resume_timer = 0.0;
        self.result_delay = 0.0;
        self.replay_player = None;
        self.pending_mash_tick = false;
        self.input.clear_buffer();

        self.logger.start_match(
            self.difficulty.as_str(),
            p_cfg.name,
            opp_cfg.name,
            opp_cfg.id.key_str(),
        );
        self.logger.log_event("BOUT_START", format!("{} vs {}", p_cfg.short_name, opp_cfg.short_name));
        self.replay_recorder.start(
            self.bout_index,
            p_cfg.id.key_str(),
            opp_cfg.name,
            opp_cfg.id.key_str(),
            self.difficulty,
        );

        self.screen = Screen::Fighting;
        if self.training_mode {
            self.trigger_banner("TRAINING ROOM", GOLD, 0.9);
        } else {
            self.audio.play_bell(2);
            self.trigger_banner("ROUND 1 - FIGHT!", CRIMSON, 1.25);
        }
    }

    fn start_replay(&mut self, data: ReplayData) {
        self.training_mode = false;
        self.bout_index = data.bout_index.min(OPPONENTS.len() - 1);
        self.player_id = FighterId::from_key_str(&data.player_id).unwrap_or(FighterId::Ippo);
        self.opponent_id = FighterId::from_key_str(&data.opponent_id)
            .unwrap_or_else(|| OPPONENTS[self.bout_index].id);
        self.difficulty = if data.difficulty == "hard" {
            Difficulty::Hard
        } else {
            Difficulty::Normal
        };
        self.audio.set_stage_bgm(match self.stage {
            StageId::KorakuenHall => 0,
            StageId::KamogawaGym => 1,
            StageId::OsakaArena => 2,
        });
        let p_cfg = fighter_config_by_id(self.player_id, true);
        let mut opp_cfg = fighter_config_by_id(self.opponent_id, self.training_mode || self.local_2p_mode);
        let ai_diff = if self.training_mode {
            if self.dummy_mode == DummyMode::CpuHard {
                Difficulty::Hard
            } else {
                Difficulty::Normal
            }
        } else {
            self.difficulty
        };
        if !self.training_mode && !self.local_2p_mode && self.difficulty == Difficulty::Hard {
            opp_cfg.max_hp = (opp_cfg.max_hp * 1.22).round();
            opp_cfg.max_stamina = (opp_cfg.max_stamina * 1.15).round();
            opp_cfg.speed = (opp_cfg.speed * 1.08).round();
        }
        self.player = Fighter::new(p_cfg, if self.training_mode { 390.0 } else { 340.0 }, 1.0, true);
        self.opponent = Fighter::new(opp_cfg, if self.training_mode { 710.0 } else { 760.0 }, -1.0, false);
        self.ai = RivalAI::new(opp_cfg.id, opp_cfg.ai_profile.unwrap(), ai_diff);
        self.input_history.clear();
        self.show_frame_data = false;
        self.tutorial_mode = false;
        self.trial_mode = false;

        self.round = 1;
        self.round_timer = 45.0;
        self.sim_time = 0.0;
        self.accumulator = 0.0;
        self.hitstop = 0.0;
        self.shake = 0.0;
        self.time_scale = 1.0;
        self.slow_mo_timer = 0.0;
        self.invert_timer = 0.0;
        self.speed_lines_timer = 0.0;
        self.cam_x = VIRTUAL_W * 0.5;
        self.cam_zoom = 1.0;
        self.cam_punch_zoom = 1.0;
        self.cam_punch_timer = 0.0;
        self.particles.clear();
        self.impact_stars.clear();
        self.popups.clear();
        self.cut_in = None;
        self.down.active = false;
        self.resume_timer = 0.0;
        self.result_delay = 0.0;
        self.input.clear_buffer();
        self.replay_player = Some(ReplayPlayer::new(data));
        self.screen = Screen::Fighting;
        self.audio.play_bell(2);
        self.trigger_banner("REPLAY - ROUND 1", GOLD, 1.15);
    }

    fn trigger_banner(&mut self, text: impl Into<String>, color: Color, dur: f32) {
        self.banner_text = text.into();
        self.banner_color = color;
        self.banner_timer = dur;
    }

    fn spawn_sweat(&mut self, x: f32, y: f32, dir: f32, count: usize) {
        for _ in 0..count {
            let spread = gen_range(-0.7, 0.7);
            let angle = if dir >= 0.0 { -0.35 } else { std::f32::consts::PI + 0.35 } + spread;
            let spd = gen_range(130.0, 380.0);
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * spd,
                vy: angle.sin() * spd - 70.0,
                size: gen_range(3.0, 6.5),
                color: if gen_range(0.0, 1.0) < 0.2 { INK } else { WHITE },
                life: gen_range(0.32, 0.58),
                max_life: 0.58,
            });
        }
    }

    fn spawn_dust(&mut self, x: f32, y: f32, dir: f32) {
        for _ in 0..3 {
            self.particles.push(Particle {
                x: x + gen_range(-5.0, 5.0),
                y: y - 2.0,
                vx: dir * gen_range(35.0, 90.0),
                vy: -gen_range(25.0, 65.0),
                size: gen_range(2.2, 4.2),
                color: Color::new(0.88, 0.84, 0.75, 1.0),
                life: 0.25,
                max_life: 0.30,
            });
        }
    }

    fn spawn_whiff(&mut self, x: f32, y: f32, dir: f32) {
        // Crisp manga air-slice puff right where a missed punch's hitbox ended
        for i in 0..5 {
            let spread = (i as f32 - 2.0) * 6.0;
            self.particles.push(Particle {
                x: x + dir * gen_range(-6.0, 6.0),
                y: y + spread,
                vx: dir * gen_range(95.0, 170.0),
                vy: spread * 4.0 - gen_range(10.0, 28.0),
                size: gen_range(2.2, 3.8),
                color: Color::new(0.76, 0.78, 0.82, 0.88),
                life: 0.16,
                max_life: 0.18,
            });
        }
    }

    fn load_jp_fonts() -> (Option<Font>, Option<Font>) {
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("assets").join("NotoSansJP-VF.ttf"));
                candidates.push(dir.join("assets").join("NotoSansJP.ttf"));
            }
        }
        candidates.push(std::path::PathBuf::from("assets/NotoSansJP-VF.ttf"));
        candidates.push(std::path::PathBuf::from("assets/NotoSansJP.ttf"));
        candidates.push(std::path::PathBuf::from("C:/Windows/Fonts/NotoSansJP-VF.ttf"));
        candidates.push(std::path::PathBuf::from("C:/Windows/Fonts/NotoSerifJP-VF.ttf"));
        for path in candidates {
            if let Ok(bytes) = std::fs::read(&path) {
                if let (Ok(small), Ok(big)) = (
                    load_ttf_font_from_bytes(&bytes),
                    load_ttf_font_from_bytes(&bytes),
                ) {
                    return (Some(small), Some(big));
                }
            }
        }
        (None, None)
    }

    fn spawn_star(&mut self, x: f32, y: f32, radius: f32, color: Color) {
        self.impact_stars.push(ImpactStar {
            x,
            y,
            radius,
            rot: gen_range(0.0, std::f32::consts::TAU),
            color,
            life: 0.18,
            max_life: 0.18,
        });
    }

    fn spawn_popup(
        &mut self,
        x: f32,
        y: f32,
        jp_text: impl Into<String>,
        sub_text: impl Into<String>,
        color: Color,
        scale: f32,
    ) {
        self.popups.push(Popup {
            x,
            y,
            vy: -48.0,
            jp_text: jp_text.into(),
            sub_text: sub_text.into(),
            color,
            scale,
            life: 0.78,
            max_life: 0.78,
        });
    }

    fn process_combat_events(&mut self, events: Vec<CombatEvent>) {
        for ev in events {
            self.check_tutorial_event(&ev);
            self.check_trial_event(&ev);
            match ev {
                CombatEvent::Whoosh { fast } => self.audio.play_whoosh(fast),
                CombatEvent::Weave => self.audio.play_whoosh(true),
                CombatEvent::JetEngine => self.audio.play_jet_engine(),
                CombatEvent::CutIn { fighter, title, duration } => {
                    self.cut_in = Some(CutIn { fighter, title, timer: duration, max_timer: duration });
                    self.hitstop = self.hitstop.max(0.20);
                }
                CombatEvent::SpeedLines { duration } => {
                    self.speed_lines_timer = self.speed_lines_timer.max(duration);
                }
                CombatEvent::Cancel { fighter, from, to } => {
                    self.audio.play_cancel();
                    self.logger.log_event("CANCEL", format!("{fighter} {}->{}", from.key_str(), to.key_str()));
                }
                CombatEvent::CancelWeave { fighter, from } => {
                    self.audio.play_cancel();
                    self.logger.log_event("CANCEL", format!("{fighter} {}->weave", from.key_str()));
                }
                CombatEvent::WeaveCancel { fighter, to, slipped } => {
                    self.audio.play_cancel();
                    let tag = if slipped { "SLIP_CANCEL" } else { "WEAVE_CANCEL" };
                    self.logger.log_event(tag, format!("{fighter} weave->{}", to.key_str()));
                }
                CombatEvent::Slip { x, y, defender, avoided } => {
                    self.spawn_popup(x, y, "ヒュッ!", "SLIP!", Color::new(0.05, 0.65, 0.91, 1.0), 1.1);
                    self.logger.log_event("SLIP", format!("{defender} avoided {}", avoided.key_str()));
                }
                CombatEvent::Block { x, y, dir, attacker, is_player_atk, mv, chip, adv_f } => {
                    let md = get_move(mv);
                    self.audio.play_block();
                    self.spawn_sweat(x, y, dir, 5);
                    self.spawn_star(x, y, 22.0, Color::new(0.32, 0.38, 0.48, 1.0));
                    self.spawn_popup(x, y - 35.0, "ガッ!", "GUARD", Color::new(0.25, 0.32, 0.42, 1.0), 0.95);
                    self.hitstop = self.hitstop.max(md.blockstop());
                    self.shake = self.shake.max(4.0);
                    if is_player_atk {
                        self.last_frame_info = Some(FrameInfo {
                            name: md.name, s: md.startup_f, a: md.active_f, r: md.recovery_f,
                            outcome: "BLOCK", adv_f,
                        });
                    }
                    self.logger.log_event("BLOCK", format!("{attacker} {} chip={chip} adv={adv_f}F", mv.key_str()));
                }
                CombatEvent::GuardCrush { x, y, dir, attacker, is_player_atk, mv, adv_f } => {
                    let md = get_move(mv);
                    self.audio.play_guard_crush();
                    self.audio.play_crowd_roar(1.1);
                    self.input.trigger_rumble(0.85, 0.65, 0.22);
                    self.spawn_sweat(x, y, dir, 14);
                    self.spawn_star(x, y, 52.0, GOLD);
                    self.spawn_popup(x, y - 42.0, "パリン!!", "GUARD CRUSH!!", GOLD, 1.45);
                    self.hitstop = self.hitstop.max(10.0 * FRAME);
                    self.shake = self.shake.max(14.0);
                    self.invert_timer = self.invert_timer.max(0.09);
                    self.speed_lines_timer = self.speed_lines_timer.max(0.42);
                    self.cam_punch_zoom = self.cam_punch_zoom.max(1.12);
                    self.cam_punch_timer = self.cam_punch_timer.max(0.35);
                    self.time_scale = self.time_scale.min(0.55);
                    self.slow_mo_timer = self.slow_mo_timer.max(0.22);
                    if is_player_atk {
                        self.last_frame_info = Some(FrameInfo {
                            name: md.name, s: md.startup_f, a: md.active_f, r: md.recovery_f,
                            outcome: "CRUSH", adv_f,
                        });
                    }
                    self.logger.log_event("GUARD_CRUSH", format!("{attacker} {} adv={adv_f}F", mv.key_str()));
                }
                CombatEvent::Armored { x, y, dir, attacker, is_player_atk, mv, dmg, adv_f } => {
                    let md = get_move(mv);
                    self.audio.play_block();
                    self.spawn_sweat(x, y, dir, 5);
                    self.spawn_star(x, y, 30.0, GOLD);
                    self.spawn_popup(x, y - 34.0, "ガツン!!", "ARMORED!", GOLD, 1.2);
                    self.hitstop = self.hitstop.max(3.0 * FRAME);
                    self.shake = self.shake.max(4.0);
                    if is_player_atk {
                        self.last_frame_info = Some(FrameInfo {
                            name: md.name, s: md.startup_f, a: md.active_f, r: md.recovery_f,
                            outcome: "ARMOR", adv_f,
                        });
                    }
                    self.logger.log_event("ARMOR", format!("{attacker} {} dmg={dmg}", mv.key_str()));
                }
                CombatEvent::Hit { x, y, dir, attacker, is_player_atk, mv, dmg, combo, adv_f, is_counter, is_punish } => {
                    let md = get_move(mv);
                    let is_heavy = md.hit_type != HitType::Light;
                    self.audio.play_hit(is_heavy, is_counter, combo);
                    if is_heavy || is_counter {
                        self.input.trigger_rumble(
                            if is_counter { 0.85 } else { 0.55 },
                            if is_counter { 0.60 } else { 0.35 },
                            if is_counter { 0.18 } else { 0.12 },
                        );
                    } else {
                        self.input.trigger_rumble(0.20, 0.18, 0.06);
                    }
                    self.spawn_sweat(x, y, dir, if is_counter { 16 } else if is_heavy { 12 } else { 6 });
                    if is_counter {
                        self.audio.play_crowd_roar(0.95);
                        self.spawn_star(x, y, 56.0, CRIMSON);
                        self.spawn_popup(x, y - 42.0, "カウンター!!", "COUNTER HIT!!", CRIMSON, 1.5);
                        self.hitstop = self.hitstop.max(md.hitstop() + 4.0 * FRAME);
                        self.shake = self.shake.max(15.0);
                        self.invert_timer = self.invert_timer.max(0.11);
                        self.speed_lines_timer = self.speed_lines_timer.max(0.48);
                        self.cam_punch_zoom = self.cam_punch_zoom.max(1.13);
                        self.cam_punch_timer = self.cam_punch_timer.max(0.34);
                        self.time_scale = self.time_scale.min(0.55);
                        self.slow_mo_timer = self.slow_mo_timer.max(0.20);
                    } else if is_punish {
                        self.spawn_star(x, y, 44.0, GOLD);
                        self.spawn_popup(x, y - 40.0, md.jp_sfx, "WHIFF PUNISH!", GOLD, 1.35);
                        self.hitstop = self.hitstop.max(md.hitstop() + 2.0 * FRAME);
                        self.shake = self.shake.max(11.0);
                        self.speed_lines_timer = self.speed_lines_timer.max(0.35);
                    } else {
                        self.spawn_star(x, y, if is_heavy { 42.0 } else { 26.0 }, if is_heavy { CRIMSON } else { INK });
                        self.spawn_popup(x, y - 34.0, md.jp_sfx, md.sfx_sub, if is_heavy { CRIMSON } else { INK }, if is_heavy { 1.25 } else { 1.0 });
                        self.hitstop = self.hitstop.max(md.hitstop());
                        self.shake = self.shake.max(if is_heavy { 10.0 } else { 4.5 });
                        if is_heavy && mv != MoveId::Dempsey {
                            self.speed_lines_timer = self.speed_lines_timer.max(0.28);
                        }
                    }
                    let outcome = if is_counter { "COUNTER" } else if is_punish { "PUNISH" } else { "HIT" };
                    if is_player_atk {
                        if self.training_mode {
                            if combo <= 1 {
                                self.training_combo_dmg = dmg;
                                self.training_combo_hits = 1;
                            } else {
                                self.training_combo_dmg += dmg;
                                self.training_combo_hits = combo;
                            }
                            self.training_last_hit_dmg = dmg;
                            self.training_last_scale_pct =
                                (combo_scale_for(combo, mv.is_super()) * 100.0).round() as i32;
                        }
                        self.last_frame_info = Some(FrameInfo {
                            name: md.name, s: md.startup_f, a: md.active_f, r: md.recovery_f,
                            outcome, adv_f,
                        });
                    }
                    self.logger.log_event(outcome, format!("{attacker} {} dmg={dmg} c={combo} adv={adv_f}F", mv.key_str()));
                }
                CombatEvent::Down { fighter_is_player, name, knockdowns } => {
                    self.input.trigger_rumble(1.0, 0.85, 0.35);
                    if self.training_mode {
                        // No KOs in Training Mode — keep boxer standing in hitstun at 1 HP until auto-refill!
                        let f = if fighter_is_player { &mut self.player } else { &mut self.opponent };
                        f.hp = 1.0;
                        f.state = FighterState::Hitstun;
                        f.state_timer = 18.0 * FRAME;
                        f.knockdowns = 0;
                        continue;
                    }
                    self.input.clear_buffer();
                    self.audio.play_down();
                    self.audio.play_crowd_roar(1.35);
                    self.rope_impulse = self.rope_impulse.max(12.0);
                    self.invert_timer = self.invert_timer.max(0.18);
                    self.hitstop = self.hitstop.max(0.22);
                    self.shake = self.shake.max(20.0);
                    self.cam_punch_zoom = self.cam_punch_zoom.max(1.18);
                    self.cam_punch_timer = self.cam_punch_timer.max(0.65);
                    self.time_scale = self.time_scale.min(0.24);
                    self.slow_mo_timer = self.slow_mo_timer.max(0.55);

                    self.down.active = true;
                    self.down.player_is_down = fighter_is_player;
                    self.down.count = 0;
                    self.down.count_timer = 0.85;
                    self.down.ai_rise_at = if self.difficulty == Difficulty::Hard {
                        if knockdowns == 1 { 4 } else { 7 }
                    } else if knockdowns == 1 {
                        5
                    } else {
                        8
                    };
                    self.trigger_banner("DOWN!!", CRIMSON, 1.0);
                    self.logger.log_event("DOWN", format!("{name} kd={knockdowns}"));
                }
                CombatEvent::RopeBounce { x, y } => {
                    self.rope_impulse = 17.0;
                    self.shake = self.shake.max(11.0);
                    self.spawn_star(x, y, 42.0, GOLD);
                    self.spawn_popup(x, y - 34.0, "ロープ反動!!", "ROPE BOUNCE!", GOLD, 1.3);
                }
                CombatEvent::CrossCounter { x, y } => {
                    self.invert_timer = self.invert_timer.max(0.14);
                    self.cam_punch_zoom = self.cam_punch_zoom.max(1.16);
                    self.cam_punch_timer = self.cam_punch_timer.max(0.40);
                    self.spawn_star(x, y, 64.0, CRIMSON);
                    self.spawn_popup(x, y - 56.0, "クロスカウンター!!", "CROSS COUNTER!!", CRIMSON, 1.55);
                }
                CombatEvent::Feint { x, y, fighter } => {
                    self.audio.play_whoosh(true);
                    self.spawn_popup(x, y, "フェイント!", "FEINT!", Color::new(0.85, 0.90, 0.98, 1.0), 0.92);
                    self.logger.log_event("FEINT", fighter.to_string());
                }
                CombatEvent::SpiritStep { x, y, fighter } => {
                    self.audio.play_trait_proc(true);
                    self.spawn_star(x, y, 40.0, GOLD);
                    self.spawn_popup(x, y - 30.0, "闘気ステップ!!", "SPIRIT STEP (-25%)", GOLD, 1.25);
                    self.logger.log_event("SPIRIT_STEP", fighter.to_string());
                }
                CombatEvent::Stagger { x, y } => {
                    self.shake = self.shake.max(10.0);
                    self.cam_punch_zoom = self.cam_punch_zoom.max(1.10);
                    self.cam_punch_timer = self.cam_punch_timer.max(0.28);
                    self.spawn_star(x, y, 48.0, GOLD);
                    self.spawn_popup(x, y - 40.0, "よろめき!!", "STAGGER!!", GOLD, 1.35);
                }
                CombatEvent::WhipCrack => {
                    self.audio.play_whip_crack();
                }
                CombatEvent::TraitProc { x, y, label, fighter_id } => {
                    let col = fighter_config_by_id(fighter_id, true).accent;
                    let high = matches!(fighter_id, FighterId::Miyata | FighterId::Volg | FighterId::Ippo);
                    self.audio.play_trait_proc(high);
                    self.spawn_star(x, y, 30.0, col);
                    self.spawn_popup(x, y - 16.0, label, "", col, 1.15);
                }
                CombatEvent::FootStep { x, y, dir, is_back, is_player } => {
                    self.spawn_dust(x, y, dir);
                    if is_player {
                        self.audio.play_step(is_back);
                    }
                }
                CombatEvent::Whiff { x, y, dir, is_body: _ } => {
                    self.spawn_whiff(x, y, dir);
                }
                CombatEvent::PivotRoll { x, y } => {
                    self.audio.play_whoosh(true);
                    self.spawn_dust(x, y, 1.0);
                    self.spawn_dust(x, y, -1.0);
                    self.spawn_popup(x, y - 48.0, "超ウィーブ!", "SUPER WEAVE!", Color::new(0.35, 0.90, 1.0, 1.0), 1.15);
                }
                CombatEvent::PivotCrush { x, y } => {
                    self.audio.play_guard_crush();
                    self.audio.play_crowd_roar(1.0);
                    self.input.trigger_rumble(0.95, 0.80, 0.28);
                    self.invert_timer = self.invert_timer.max(0.18);
                    self.cam_punch_zoom = self.cam_punch_zoom.max(1.20);
                    self.cam_punch_timer = self.cam_punch_timer.max(0.55);
                    self.shake = self.shake.max(15.0);
                    self.hitstop = self.hitstop.max(0.22);
                    self.time_scale = 0.28;
                    self.slow_mo_timer = self.slow_mo_timer.max(0.55);
                    self.speed_lines_timer = self.speed_lines_timer.max(0.45);
                    self.spawn_star(x, y, 76.0, CRIMSON);
                    self.spawn_popup(x, y - 58.0, "捕まえた!!", "WEAVE CATCH!! (3S STUN)", CRIMSON, 1.55);
                }
            }
        }
    }

    fn rise_from_down(&mut self) {
        self.input.clear_buffer();
        let is_player = self.down.player_is_down;
        let count = self.down.count;
        self.down.active = false;

        // Recover downed fighter's HP/stamina
        {
            let f = if is_player { &mut self.player } else { &mut self.opponent };
            f.state = FighterState::Idle;
            let is_hard_rival = !is_player && self.difficulty == Difficulty::Hard;
            let hp_ratio = if f.knockdowns == 1 {
                if is_hard_rival { 0.65 } else { 0.55 }
            } else if is_hard_rival {
                0.45
            } else {
                0.35
            };
            f.hp = (f.max_hp * hp_ratio).round();
            f.hp_trail = f.hp;
            f.hp_trail_delay = 0.0;
            f.stamina = f.max_stamina * 0.7;
            f.invuln_timer = 0.5;
        }

        // Positional reset to neutral ring spacing + short READY... BOX! timer before combat resumes!
        self.player.x = 390.0;
        self.player.vx = 0.0;
        self.player.facing = 1.0;
        self.player.state = FighterState::Idle;
        self.player.current_move = None;
        self.player.move_phase = MovePhase::None;

        self.opponent.x = 710.0;
        self.opponent.vx = 0.0;
        self.opponent.facing = -1.0;
        self.opponent.state = FighterState::Idle;
        self.opponent.current_move = None;
        self.opponent.move_phase = MovePhase::None;

        self.resume_timer = 1.15;
        let name = if is_player { self.player.config.short_name } else { self.opponent.config.short_name };
        self.logger.log_event("RISE", format!("{name} at count {count}"));
        self.trigger_banner("GET READY...", GOLD, 0.9);
    }

    fn end_bout(&mut self, player_won: bool, reason: &str) {
        self.input.clear_buffer();
        self.down.active = false;
        self.audio.play_bell(3);
        if player_won {
            self.player.state = FighterState::Victory;
        } else {
            self.opponent.state = FighterState::Victory;
        }
        self.last_player_won = player_won;
        self.last_reason = reason.to_string();
        self.result_delay = 0.9;
        if self.net_session.is_some() || self.local_2p_mode {
            if player_won {
                self.set_p1_wins += 1;
            } else {
                self.set_p2_wins += 1;
            }
        }

        let winner_name = if player_won {
            self.player.config.name
        } else {
            self.opponent.config.name
        };
        if self.replay_player.is_none() {
            self.replay_recorder.finish(format!("WINNER: {winner_name} ({reason})"));
            self.logger.log_event("BOUT_END", format!("winner={winner_name} ({reason})"));
            self.logger.end_match(MatchResultLog {
                winner: winner_name.to_string(),
                player_won,
                reason: reason.to_string(),
                round: self.round,
                player_stats: self.player.stats,
            });
        }
    }

    fn record_input_history(&mut self, inp: &FighterInput) {
        let label = replay::encode_input(inp);
        let disp = if label.is_empty() { "·".to_string() } else { label };
        if let Some(last) = self.input_history.last_mut() {
            if last.0 == disp {
                last.1 = last.1.saturating_add(1);
                return;
            }
        }
        if disp != "·" || !self.input_history.is_empty() {
            self.input_history.push((disp, 1));
            if self.input_history.len() > 12 {
                self.input_history.remove(0);
            }
        }
    }

    fn start_online_match(&mut self) {
        if let Some(sess) = &self.net_session {
            self.player = sess.sim.p1.clone();
            self.opponent = sess.sim.p2.clone();
            self.player_id = self.player.config.id;
            self.opponent_id = self.opponent.config.id;
        }
        self.training_mode = false;
        self.tutorial_mode = false;
        self.trial_mode = false;
        self.local_2p_mode = false;
        self.tournament_mode = false;
        self.replay_player = None;
        self.replay_recorder.start(
            0,
            self.player.config.id.key_str(),
            self.opponent.config.name,
            self.opponent.config.id.key_str(),
            Difficulty::Normal,
        );
        self.round = 1;
        self.round_timer = 45.0;
        self.hitstop = 0.0;
        self.shake = 0.0;
        self.time_scale = 1.0;
        self.slow_mo_timer = 0.0;
        self.invert_timer = 0.0;
        self.speed_lines_timer = 0.0;
        self.particles.clear();
        self.impact_stars.clear();
        self.popups.clear();
        self.cut_in = None;
        self.down.active = false;
        self.resume_timer = 0.0;
        self.result_delay = 0.0;
        self.input.clear_buffer();
        self.screen = Screen::Fighting;
        self.audio.play_bell(2);
        self.trigger_banner("ONLINE BOUT - FIGHT!", CRIMSON, 1.25);
    }

    fn step_online_frame(&mut self) {
        let local_fid = match &self.net_session {
            Some(s) => s.local_id,
            None => return,
        };
        let local_inp = self.input.sample_combat_input(local_fid, false);
        let mash = self.down.active && self.pending_mash_tick;
        self.pending_mash_tick = false;
        let local_bits = local_inp.to_net_bits(local_fid, mash);
        self.input.consume((local_inp.attack.is_some(), local_inp.weave, local_inp.dempsey));
        self.input.decay_buffer(FRAME);

        let events = if let Some(sess) = &mut self.net_session {
            if sess.peer_timed_out() {
                self.net_session = None;
                self.online_status = "DISCONNECTED: Peer timed out (8s with no packets).".to_string();
                self.screen = Screen::Online;
                self.menu_idx = 0;
                return;
            }
            if sess.should_throttle() {
                sess.poll_network();
                return;
            }
            let evs = sess.advance_frame(local_bits);
            let (p1_i, p1_m) = FighterInput::from_net_bits(sess.last_p1_bits, sess.sim.p1.config.id);
            let (p2_i, _) = FighterInput::from_net_bits(sess.last_p2_bits, sess.sim.p2.config.id);
            self.replay_recorder.record_frame(Some(p1_i), Some(p2_i), p1_m);
            self.player = sess.sim.p1.clone();
            self.opponent = sess.sim.p2.clone();
            self.round = sess.sim.round;
            self.round_timer = sess.sim.round_frames as f32 * FRAME;
            self.down.active = sess.sim.down.active;
            self.down.player_is_down = sess.sim.down.p1_is_down;
            self.down.count = sess.sim.down.count;
            evs
        } else {
            return;
        };

        let mut combat_evs = Vec::new();
        for ev in events {
            match ev {
                SimEvent::Combat(c) => combat_evs.push(c),
                SimEvent::Bell(n) => self.audio.play_bell(n),
                SimEvent::Banner { text, is_gold, duration } => {
                    self.trigger_banner(text, if is_gold { GOLD } else { CRIMSON }, duration);
                }
                SimEvent::BoutEnd { p1_won, reason } => {
                    self.end_bout(p1_won, reason);
                }
            }
        }
        self.process_combat_events(combat_evs);
    }

    fn step_fixed_combat(&mut self, dt: f32) {
        self.sim_time += dt;

        // Effects decay
        self.shake = (self.shake - dt * 42.0).max(0.0);
        self.rope_impulse = (self.rope_impulse * (1.0 - dt * 4.5).max(0.0)).max(0.0);
        if self.rope_impulse < 0.1 {
            self.rope_impulse = 0.0;
        }
        self.rope_phase += dt * 42.0;
        self.invert_timer = (self.invert_timer - dt).max(0.0);
        self.speed_lines_timer = (self.speed_lines_timer - dt).max(0.0);
        self.banner_timer = (self.banner_timer - dt).max(0.0);
        if let Some(ci) = &mut self.cut_in {
            ci.timer -= dt;
            if ci.timer <= 0.0 {
                self.cut_in = None;
            }
        }
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy += 700.0 * dt;
            p.life -= dt;
        }
        self.particles.retain(|p| p.life > 0.0);
        for s in &mut self.impact_stars {
            s.life -= dt;
        }
        self.impact_stars.retain(|s| s.life > 0.0);
        for pop in &mut self.popups {
            pop.y += pop.vy * dt;
            pop.life -= dt;
        }
        self.popups.retain(|p| p.life > 0.0);

        if self.result_delay > 0.0 {
            self.result_delay -= dt;
            if self.result_delay <= 0.0 {
                self.down.active = false;
                if self.replay_player.is_some() {
                    self.replay_player = None;
                    self.saved_replays = list_saved_replays();
                    self.screen = Screen::Replays;
                    self.menu_idx = 0;
                } else {
                    self.screen = Screen::Result;
                    self.menu_idx = 0;
                }
            }
            return;
        }

        // Online Rollback Netcode path!
        if self.net_session.is_some() {
            self.step_online_frame();
            return;
        }

        // If playing a replay, pull the exact recorded (p_inp, o_inp, p_mash) for this 60Hz frame!
        let replay_tick = if let Some(rp) = &mut self.replay_player {
            if rp.is_finished() {
                self.replay_player = None;
                self.saved_replays = list_saved_replays();
                self.screen = Screen::Replays;
                self.menu_idx = 0;
                return;
            }
            Some(rp.next_frame())
        } else {
            None
        };

        if self.hitstop > 0.0 {
            self.hitstop = (self.hitstop - FRAME).max(0.0);
            if self.replay_player.is_none() {
                self.replay_recorder.record_frame(None, None, false);
                self.logger.record_frame(self.sim_time, self.round, self.round_timer, &self.player, &self.opponent, &self.ai);
            }
            return;
        }

        // Short referee restart timer after a knockdown rise (both fighters hold neutral stance until BOX!)
        if self.resume_timer > 0.0 {
            self.resume_timer = (self.resume_timer - dt).max(0.0);
            self.player.anim_time += dt;
            self.opponent.anim_time += dt;
            self.input.clear_buffer();
            if self.replay_player.is_none() {
                self.replay_recorder.record_frame(None, None, false);
                self.logger.record_frame(self.sim_time, self.round, self.round_timer, &self.player, &self.opponent, &self.ai);
            }
            if self.resume_timer == 0.0 {
                self.audio.play_bell(1);
                self.trigger_banner("BOX!!", CRIMSON, 0.75);
            }
            return;
        }

        // Knockdown 10-count
        if self.down.active {
            let mash_now = if let Some((_, _, pm)) = replay_tick {
                pm
            } else {
                let m = self.pending_mash_tick;
                self.pending_mash_tick = false;
                m
            };

            if mash_now && self.down.player_is_down && self.player.knockdowns < 3 {
                let step = if self.player.knockdowns == 1 { 14.0 } else { 10.0 };
                self.player.down_recover_progress = (self.player.down_recover_progress + step).min(100.0);
                self.shake = self.shake.max(2.0);
                if self.player.down_recover_progress >= 100.0 {
                    if self.replay_player.is_none() {
                        self.replay_recorder.record_frame(None, None, true);
                    }
                    self.rise_from_down();
                    return;
                }
            }

            let mut evs = Vec::new();
            let mut c = (false, false, false);
            step_fighter(&mut self.player, &mut self.opponent, dt, None, &mut c, &mut evs);
            step_fighter(&mut self.opponent, &mut self.player, dt, None, &mut c, &mut evs);
            if self.replay_player.is_none() {
                self.replay_recorder.record_frame(None, None, mash_now);
                self.logger.record_frame(self.sim_time, self.round, self.round_timer, &self.player, &self.opponent, &self.ai);
            }

            let kd_count = if self.down.player_is_down {
                self.player.knockdowns
            } else {
                self.opponent.knockdowns
            };

            if kd_count >= 3 {
                self.down.count_timer -= dt;
                if self.down.count_timer <= 0.0 {
                    self.trigger_banner("T.K.O.!!", CRIMSON, 1.5);
                    self.end_bout(!self.down.player_is_down, "T.K.O. (3 KNOCKDOWNS)");
                }
                return;
            }

            if self.down.player_is_down {
                self.player.down_recover_progress = (self.player.down_recover_progress - dt * 12.0).max(0.0);
            }

            self.down.count_timer -= dt;
            if self.down.count_timer <= 0.0 {
                self.down.count += 1;
                self.down.count_timer = 0.85;
                self.audio.play_block();

                if !self.down.player_is_down && self.down.count >= self.down.ai_rise_at {
                    self.rise_from_down();
                    return;
                }
                if self.down.count >= 10 {
                    self.trigger_banner("K.O.!!", CRIMSON, 1.5);
                    self.end_bout(!self.down.player_is_down, "KNOCKOUT (10-COUNT)");
                }
            }
            return;
        }

        // Active boxing frame!
        let (p_inp, o_inp) = if let Some((rp_p, rp_o, _)) = replay_tick {
            (rp_p, rp_o)
        } else if self.local_2p_mode {
            let p_i = self.input.sample_combat_input(self.player.config.id, false);
            let o_i = self.input.sample_p2_combat_input(self.opponent.config.id);
            self.replay_recorder.record_frame(Some(p_i), Some(o_i), false);
            (p_i, o_i)
        } else if self.training_mode {
            let sampled = if self.trial_mode && self.trial_demo_active {
                self.sample_trial_demo_input()
            } else {
                self.input.sample_combat_input(
                    if self.dummy_recording { self.opponent.config.id } else { self.player.config.id },
                    false,
                )
            };
            if self.dummy_recording {
                // Player controls the dummy directly while recording (max 300 frames = 5s)
                let bits = sampled.to_net_bits(self.opponent.config.id, false);
                self.dummy_recorded.push(bits);
                if self.dummy_recorded.len() >= 300 {
                    self.dummy_recording = false;
                }
                (FighterInput::default(), sampled)
            } else {
                self.record_input_history(&sampled);
                if self.opponent.state == FighterState::Hitstun {
                    self.dummy_was_hit = true;
                }
                let o_i = if self.tutorial_mode && self.tutorial_step == 4 && self.tutorial_clear_timer <= 0.0 {
                    // Lesson 5 (Weave Slip): Miyata walks into jab range and throws periodic jabs!
                    let dist = (self.player.x - self.opponent.x).abs();
                    self.tutorial_jab_timer = (self.tutorial_jab_timer - dt).max(0.0);
                    if dist > 118.0 {
                        let dir = if self.player.x > self.opponent.x { 1 } else { -1 };
                        FighterInput { move_x: dir, ..Default::default() }
                    } else if self.tutorial_jab_timer <= 0.0 {
                        self.tutorial_jab_timer = 1.15;
                        FighterInput { attack: Some(MoveId::Jab), ..Default::default() }
                    } else {
                        FighterInput::default()
                    }
                } else if self.dummy_playing && !self.dummy_recorded.is_empty() {
                    let bits = self.dummy_recorded[self.dummy_play_idx % self.dummy_recorded.len()];
                    self.dummy_play_idx = (self.dummy_play_idx + 1) % self.dummy_recorded.len();
                    FighterInput::from_net_bits(bits, self.opponent.config.id).0
                } else {
                    match self.dummy_mode {
                        DummyMode::Stand => FighterInput::default(),
                        DummyMode::GuardHigh => FighterInput { guard: true, down: false, ..Default::default() },
                        DummyMode::GuardBody => FighterInput { guard: true, down: true, ..Default::default() },
                        DummyMode::GuardAfterHit => {
                            if self.dummy_was_hit && self.opponent.state != FighterState::Hitstun {
                                let need_low = self
                                    .player
                                    .current_move
                                    .map(|m| get_move(m).height == MoveHeight::Body)
                                    .unwrap_or(false);
                                FighterInput { guard: true, down: need_low, ..Default::default() }
                            } else {
                                FighterInput::default()
                            }
                        }
                        DummyMode::RandomBlock => {
                            if self.player.state == FighterState::Attack {
                                if !self.dummy_rand_rolled {
                                    self.dummy_rand_rolled = true;
                                    self.dummy_rand_guard = gen_range(0.0_f32, 1.0_f32) < 0.5;
                                }
                                if self.dummy_rand_guard {
                                    let need_low = self
                                        .player
                                        .current_move
                                        .map(|m| get_move(m).height == MoveHeight::Body)
                                        .unwrap_or(false);
                                    FighterInput { guard: true, down: need_low, ..Default::default() }
                                } else {
                                    FighterInput::default()
                                }
                            } else {
                                self.dummy_rand_rolled = false;
                                FighterInput::default()
                            }
                        }
                        DummyMode::SuperWeaveReversal => {
                            let dir = if self.player.x >= self.opponent.x { 1 } else { -1 };
                            let dist = (self.player.x - self.opponent.x).abs();
                            if self.opponent.state == FighterState::Weave
                                && !self.opponent.weave_is_pivot
                                && self.opponent.weave_elapsed >= 0.11
                            {
                                FighterInput { weave: true, move_x: dir, ..Default::default() }
                            } else if self.opponent.can_act() {
                                self.dummy_sw_timer = (self.dummy_sw_timer - dt).max(0.0);
                                if dist > 165.0 {
                                    FighterInput { move_x: dir, ..Default::default() }
                                } else if self.dummy_sw_timer <= 0.0 && self.opponent.weave_cooldown <= 0.0 {
                                    self.dummy_sw_timer = 1.45;
                                    FighterInput { weave: true, move_x: dir, ..Default::default() }
                                } else {
                                    FighterInput::default()
                                }
                            } else {
                                FighterInput::default()
                            }
                        }
                        DummyMode::CpuNormal | DummyMode::CpuHard => {
                            self.ai.get_input(dt, &self.opponent, &self.player)
                        }
                    }
                };
                (sampled, o_i)
            }
        } else {
            let p_i = self.input.sample_combat_input(self.player.config.id, false);
            let o_i = self.ai.get_input(dt, &self.opponent, &self.player);
            self.replay_recorder.record_frame(Some(p_i), Some(o_i), false);
            (p_i, o_i)
        };

        let mut p_consumed = (false, false, false);
        let mut o_consumed = (false, false, false);
        let mut events = Vec::new();

        step_fighter(&mut self.player, &mut self.opponent, dt, Some(p_inp), &mut p_consumed, &mut events);
        step_fighter(&mut self.opponent, &mut self.player, dt, Some(o_inp), &mut o_consumed, &mut events);

        if self.replay_player.is_none() {
            self.input.consume(p_consumed);
            if !self.training_mode {
                self.logger.record_frame(self.sim_time, self.round, self.round_timer, &self.player, &self.opponent, &self.ai);
            }
            self.input.decay_buffer(dt);
        }
        self.process_combat_events(events);

        // Training, Tutorial & Combo Trial Mode: infinite clock + auto-refill + progression!
        if self.training_mode {
            if self.tutorial_mode && self.tutorial_clear_timer > 0.0 {
                self.tutorial_clear_timer = (self.tutorial_clear_timer - dt).max(0.0);
                if self.tutorial_clear_timer == 0.0 {
                    let next = self.tutorial_step + 1;
                    self.setup_tutorial_lesson(next);
                }
            }
            if self.trial_mode {
                if self.trial_demo_active {
                    if self.trial_demo_done_timer > 0.0 {
                        self.trial_demo_done_timer = (self.trial_demo_done_timer - dt).max(0.0);
                        if self.trial_demo_done_timer == 0.0 {
                            self.setup_trial_char(self.trial_char_idx, self.trial_variant_idx);
                            self.trigger_banner("YOUR TURN!!", GOLD, 0.9);
                        }
                    }
                } else if self.trial_clear_timer > 0.0 {
                    self.trial_clear_timer = (self.trial_clear_timer - dt).max(0.0);
                    if self.trial_clear_timer == 0.0 {
                        let next_linear = (self.trial_char_idx * 2 + self.trial_variant_idx + 1) % 12;
                        self.setup_trial_char(next_linear / 2, next_linear % 2);
                    }
                } else if self.trial_step_idx > 0 && self.opponent.state != FighterState::Hitstun {
                    // Combo dropped — reset progress so it must be landed as a true combo!
                    self.trial_step_idx = 0;
                }
            }
            let busy = matches!(
                self.player.state,
                FighterState::Attack | FighterState::Hitstun | FighterState::Blockstun | FighterState::Weave
            ) || matches!(
                self.opponent.state,
                FighterState::Attack | FighterState::Hitstun | FighterState::Blockstun | FighterState::Weave
            );
            if busy {
                self.training_idle_timer = 0.0;
            } else {
                self.training_idle_timer += dt;
                if self.training_idle_timer >= 0.55 {
                    self.dummy_was_hit = false;
                }
                if self.training_idle_timer >= 1.05 {
                    self.player.hp = self.player.max_hp;
                    self.player.hp_trail = self.player.max_hp;
                    self.player.stamina = self.player.max_stamina;
                    if self.training_auto_spirit {
                        self.player.spirit = 100.0;
                    }
                    self.opponent.hp = self.opponent.max_hp;
                    self.opponent.hp_trail = self.opponent.max_hp;
                    self.opponent.stamina = self.opponent.max_stamina;
                }
            }
            return;
        }

        // Round timer
        self.round_timer -= dt;
        if self.round_timer <= 0.0 {
            if self.round < 3 {
                self.round += 1;
                self.round_timer = 45.0;
                self.input.clear_buffer();
                self.player.reset_for_round(340.0, 1.0);
                self.opponent.reset_for_round(760.0, -1.0);
                self.audio.play_bell(2);
                self.trigger_banner(format!("ROUND {} - FIGHT!", self.round), GOLD, 1.25);
            } else {
                let p_score = self.player.hp / self.player.max_hp - self.player.knockdowns as f32 * 0.2;
                let o_score = self.opponent.hp / self.opponent.max_hp - self.opponent.knockdowns as f32 * 0.2;
                self.end_bout(p_score >= o_score, "JUDGES' DECISION");
            }
        }
    }

    fn update(&mut self, real_dt: f32) {
        self.input.poll_events();
        self.audio.set_bgm_fighting(self.screen == Screen::Fighting);

        if let Some((_, t)) = &mut self.status_toast {
            *t -= real_dt;
            if *t <= 0.0 {
                self.status_toast = None;
            }
        }

        self.input.tick_rumble(real_dt);
        if is_key_pressed(KeyCode::F11) {
            let next = !self.input.settings.fullscreen;
            self.input.set_fullscreen_mode(next);
        }
        if self.screen == Screen::Fighting && is_key_pressed(KeyCode::F) {
            self.show_frame_data = !self.show_frame_data;
        }

        // Dynamic camera update (always smooth in real time!)
        let mid_x = (self.player.x + self.opponent.x) * 0.5;
        let dist = (self.opponent.x - self.player.x).abs();
        let mut target_zoom: f32 = if self.screen == Screen::Fighting {
            if dist < 150.0 { 1.06 } else if dist < 240.0 { 1.03 } else { 1.0 }
        } else {
            1.0
        };
        if self.cam_punch_timer > 0.0 {
            self.cam_punch_timer = (self.cam_punch_timer - real_dt).max(0.0);
            target_zoom = target_zoom.max(self.cam_punch_zoom);
            if self.cam_punch_timer == 0.0 {
                self.cam_punch_zoom = 1.0;
            }
        }
        let blend = 1.0 - (-8.0 * real_dt).exp();
        self.cam_zoom += (target_zoom - self.cam_zoom) * blend;
        let half_w = (VIRTUAL_W * 0.5) / self.cam_zoom;
        let target_x = mid_x.clamp(half_w, VIRTUAL_W - half_w);
        self.cam_x += (target_x - self.cam_x) * blend;

        if self.screen != Screen::Fighting {
            self.player.anim_time += real_dt;
            self.opponent.anim_time += real_dt;
            self.update_menus();
            return;
        }

        // Replay Playback controls (when watching a saved replay!)
        if self.replay_player.is_some() {
            let nav = self.input.poll_menu_nav();
            if nav.back || self.input.pause_pressed() {
                self.replay_player = None;
                self.saved_replays = list_saved_replays();
                self.screen = Screen::Replays;
                self.menu_idx = 0;
                return;
            }
            if is_key_pressed(KeyCode::R) {
                if let Some(rp) = &self.replay_player {
                    let cloned = rp.data.clone();
                    self.start_replay(cloned);
                    return;
                }
            }
            if let Some(rp) = &mut self.replay_player {
                if nav.confirm {
                    rp.paused = !rp.paused;
                }
                if nav.nav_x < 0 && rp.speed_idx > 0 {
                    rp.speed_idx -= 1;
                }
                if nav.nav_x > 0 && rp.speed_idx + 1 < replay::REPLAY_SPEEDS.len() {
                    rp.speed_idx += 1;
                }
                if rp.paused {
                    return;
                }
            }
            let spd = self.replay_player.as_ref().map(|r| r.speed()).unwrap_or(1.0);
            if self.slow_mo_timer > 0.0 {
                self.slow_mo_timer = (self.slow_mo_timer - real_dt).max(0.0);
                if self.slow_mo_timer == 0.0 {
                    self.time_scale = 1.0;
                }
            }
            self.accumulator += real_dt.min(0.05) * self.time_scale * spd;
            while self.accumulator >= FRAME {
                self.accumulator -= FRAME;
                self.step_fixed_combat(FRAME);
                if self.screen != Screen::Fighting {
                    break;
                }
            }
            return;
        }

        // Live Fighting mode inputs (sampled every render frame so taps are never missed!)
        if self.input.pause_pressed() {
            self.screen = Screen::Pause;
            self.menu_idx = 0;
            return;
        }

        if self.training_mode {
            if self.tutorial_mode {
                if self.tutorial_step >= 12 {
                    if is_key_pressed(KeyCode::Enter)
                        || is_key_pressed(KeyCode::Space)
                        || is_mouse_button_pressed(MouseButton::Left)
                    {
                        self.tutorial_mode = false;
                        self.training_mode = false;
                        self.screen = Screen::Title;
                        self.menu_idx = 0;
                        return;
                    }
                } else {
                    if is_key_pressed(KeyCode::Tab) {
                        let next = (self.tutorial_step + 1).min(12);
                        self.setup_tutorial_lesson(next);
                    }
                    if is_key_pressed(KeyCode::R) {
                        self.setup_tutorial_lesson(self.tutorial_step);
                    }
                }
                if is_key_pressed(KeyCode::M) {
                    self.prev_screen_before_movelist = Screen::Fighting;
                    self.screen = Screen::MoveList;
                    return;
                }
            } else if self.trial_mode {
                let (mx, my) = Self::virtual_mouse();
                let demo_clicked = is_mouse_button_pressed(MouseButton::Left)
                    && Self::pt_in(mx, my, VIRTUAL_W - 392.0, VIRTUAL_H - 110.0, 174.0, 26.0);
                if is_key_pressed(KeyCode::E) || demo_clicked {
                    if self.trial_demo_active {
                        self.setup_trial_char(self.trial_char_idx, self.trial_variant_idx);
                        self.trigger_banner("YOUR TURN!!", GOLD, 0.8);
                    } else {
                        self.start_trial_demo();
                    }
                }
                if is_key_pressed(KeyCode::Tab) {
                    let next_linear = (self.trial_char_idx * 2 + self.trial_variant_idx + 1) % 12;
                    self.setup_trial_char(next_linear / 2, next_linear % 2);
                }
                if is_key_pressed(KeyCode::R) {
                    self.setup_trial_char(self.trial_char_idx, self.trial_variant_idx);
                }
                if is_key_pressed(KeyCode::Backspace) {
                    self.trial_demo_active = false;
                    self.menu_idx = self.trial_char_idx * 2 + self.trial_variant_idx;
                    self.screen = Screen::Trials;
                    return;
                }
                if is_key_pressed(KeyCode::M) {
                    self.prev_screen_before_movelist = Screen::Fighting;
                    self.screen = Screen::MoveList;
                    return;
                }
            } else {
                if is_key_pressed(KeyCode::Key1) {
                    self.cycle_dummy_mode();
                }
                if is_key_pressed(KeyCode::Key2) {
                    self.training_auto_spirit = !self.training_auto_spirit;
                    if self.training_auto_spirit {
                        self.player.spirit = 100.0;
                    }
                }
                if is_key_pressed(KeyCode::Key3) {
                    if self.dummy_recording {
                        self.dummy_recording = false;
                    } else {
                        self.dummy_playing = false;
                        self.dummy_recorded.clear();
                        self.dummy_recording = true;
                        self.input.clear_buffer();
                    }
                }
                if is_key_pressed(KeyCode::Key4) && !self.dummy_recorded.is_empty() {
                    self.dummy_recording = false;
                    self.dummy_playing = !self.dummy_playing;
                    self.dummy_play_idx = 0;
                }
                if is_key_pressed(KeyCode::R) {
                    self.reset_training_positions();
                }
                if is_key_pressed(KeyCode::M) {
                    self.prev_screen_before_movelist = Screen::Fighting;
                    self.screen = Screen::MoveList;
                    return;
                }
            }
        }

        if self.down.active {
            if self.down.player_is_down && self.input.any_mash_pressed() && self.player.knockdowns < 3 {
                self.pending_mash_tick = true;
            } else if !self.down.player_is_down
                && self.local_2p_mode
                && self.input.p2_any_mash_pressed()
                && self.opponent.knockdowns < 3
            {
                let inc = if self.opponent.knockdowns == 1 { 18.0 } else { 12.0 };
                self.opponent.down_recover_progress = (self.opponent.down_recover_progress + inc).min(100.0);
                if self.opponent.down_recover_progress >= 100.0 {
                    self.rise_from_down();
                }
            }
        } else if self.resume_timer <= 0.0 {
            let fid = if let Some(sess) = &self.net_session {
                sess.local_id
            } else {
                self.player.config.id
            };
            let _ = self.input.sample_combat_input(fid, true);
        }

        // Slow-motion timer runs in real time
        if self.slow_mo_timer > 0.0 {
            self.slow_mo_timer = (self.slow_mo_timer - real_dt).max(0.0);
            if self.slow_mo_timer == 0.0 {
                self.time_scale = 1.0;
            }
        }

        // Fixed 60Hz fighting game simulation step!
        self.accumulator += real_dt.min(0.05) * self.time_scale;
        while self.accumulator >= FRAME {
            self.accumulator -= FRAME;
            self.step_fixed_combat(FRAME);
            if self.screen != Screen::Fighting {
                break;
            }
        }
    }

    fn virtual_mouse() -> (f32, f32) {
        let sw = screen_width();
        let sh = screen_height();
        let scale = (sw / VIRTUAL_W).min(sh / VIRTUAL_H);
        let view_w = VIRTUAL_W * scale;
        let view_h = VIRTUAL_H * scale;
        let vp_x = (sw - view_w) * 0.5;
        let vp_y = (sh - view_h) * 0.5;
        let (mx, my) = mouse_position();
        ((mx - vp_x) / scale, (my - vp_y) / scale)
    }

    fn pt_in(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
        mx >= x && mx <= x + w && my >= y && my <= y + h
    }

    fn update_menus(&mut self) {
        // Rebind capture inside Settings
        if self.screen == Screen::Settings {
            if let Some((act_idx, col)) = self.listening_rebind {
                if is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Right) {
                    self.listening_rebind = None;
                    return;
                }
                if col == 0 {
                    if let Some(k) = self.input.capture_rebind_key() {
                        self.input.settings.keys[act_idx] = key_to_str(k);
                        self.input.save_settings();
                        self.listening_rebind = None;
                    }
                } else if let Some(b) = self.input.capture_rebind_pad() {
                    self.input.settings.pad[act_idx] = b;
                    self.input.save_settings();
                    self.listening_rebind = None;
                }
                return;
            }
        }

        let nav = self.input.poll_menu_nav();
        let (mx, my) = Self::virtual_mouse();
        let mouse_moved = (mx - self.last_mouse_pos.0).abs() > 1.0 || (my - self.last_mouse_pos.1).abs() > 1.0;
        self.last_mouse_pos = (mx, my);
        let left_click = is_mouse_button_pressed(MouseButton::Left);
        let right_click = is_mouse_button_pressed(MouseButton::Right);
        let back_pressed = nav.back || right_click;

        match self.screen {
            Screen::Title => {
                // Intercept input if GitHub Auto-Update modal is active on Title screen!
                if !self.updater.dismissed {
                    match self.updater.get_state() {
                        UpdateState::Available(info) => {
                            let step = if nav.nav_x != 0 { nav.nav_x } else { nav.nav_y };
                            if step != 0 {
                                self.update_btn_idx = 1 - self.update_btn_idx;
                                self.audio.play_step(false);
                            }
                            let mut click_confirm = false;
                            if mouse_moved || left_click {
                                if Self::pt_in(mx, my, 290.0, 354.0, 240.0, 48.0) {
                                    self.update_btn_idx = 0;
                                    if left_click { click_confirm = true; }
                                } else if Self::pt_in(mx, my, 570.0, 354.0, 240.0, 48.0) {
                                    self.update_btn_idx = 1;
                                    if left_click { click_confirm = true; }
                                }
                            }
                            if back_pressed {
                                self.updater.dismissed = true;
                            } else if nav.confirm || click_confirm {
                                if self.update_btn_idx == 0 {
                                    self.updater.start_download_and_apply(info);
                                } else {
                                    self.updater.dismissed = true;
                                }
                            }
                            return;
                        }
                        UpdateState::Downloading => return,
                        UpdateState::Failed(_) => {
                            if back_pressed || nav.confirm || left_click {
                                self.updater.dismissed = true;
                            }
                            return;
                        }
                        _ => {}
                    }
                }

                // 0: Tournament, 1: 1P vs CPU, 2: Local 2P, 3: Online Rollback, 4: Tutorial, 5: Combo Trials, 6: Training, 7: Replays, 8: Difficulty, 9: Settings, 10: Exit
                let count = 11usize;
                let step = if nav.nav_y != 0 { nav.nav_y } else { nav.nav_x };
                if step != 0 {
                    self.menu_idx = ((self.menu_idx as i32 + step as i32).rem_euclid(count as i32)) as usize;
                    self.audio.play_step(false);
                }
                let mut mouse_confirm = false;
                if mouse_moved || left_click {
                    for i in 0..count {
                        if Self::pt_in(mx, my, 280.0, 128.0 + i as f32 * 34.5, 540.0, 29.0) {
                            if self.menu_idx != i {
                                self.menu_idx = i;
                                self.audio.play_step(false);
                            }
                            if left_click {
                                mouse_confirm = true;
                            }
                            break;
                        }
                    }
                }
                if nav.confirm || mouse_confirm {
                    self.net_session = None;
                    self.set_p1_wins = 0;
                    self.set_p2_wins = 0;
                    self.tutorial_mode = false;
                    self.trial_mode = false;
                    match self.menu_idx {
                        0 => {
                            self.tournament_mode = true;
                            self.training_mode = false;
                            self.local_2p_mode = false;
                            self.select_step = 0;
                            self.screen = Screen::Select;
                            self.menu_idx = 0;
                        }
                        1 => {
                            self.tournament_mode = false;
                            self.training_mode = false;
                            self.local_2p_mode = false;
                            self.select_step = 0;
                            self.screen = Screen::Select;
                            self.menu_idx = 0;
                        }
                        2 => {
                            self.tournament_mode = false;
                            self.training_mode = false;
                            self.local_2p_mode = true;
                            self.select_step = 0;
                            self.screen = Screen::Select;
                            self.menu_idx = 0;
                        }
                        3 => {
                            self.tournament_mode = false;
                            self.training_mode = false;
                            self.local_2p_mode = false;
                            self.online_editing_addr = false;
                            self.online_status = "Host on UDP 7777 or enter peer IP:PORT to join.".to_string();
                            self.screen = Screen::Online;
                            self.menu_idx = 0;
                        }
                        4 => {
                            self.start_tutorial();
                        }
                        5 => {
                            self.screen = Screen::Trials;
                            self.menu_idx = 0;
                        }
                        6 => {
                            self.tournament_mode = false;
                            self.training_mode = true;
                            self.local_2p_mode = false;
                            self.stage = StageId::KamogawaGym;
                            self.select_step = 0;
                            self.screen = Screen::Select;
                            self.menu_idx = 0;
                        }
                        7 => {
                            self.saved_replays = list_saved_replays();
                            self.screen = Screen::Replays;
                            self.menu_idx = 0;
                        }
                        8 => {
                            self.difficulty = if self.difficulty == Difficulty::Normal {
                                Difficulty::Hard
                            } else {
                                Difficulty::Normal
                            };
                        }
                        9 => {
                            self.prev_screen_before_settings = Screen::Title;
                            self.screen = Screen::Settings;
                            self.settings_row = 0;
                        }
                        10 => std::process::exit(0),
                        _ => {}
                    }
                }
            }
            Screen::Online => {
                // Poll active handshake if waiting for peer + check 10s join timeout!
                let mut timed_out = false;
                if let Some(sess) = &mut self.net_session {
                    if sess.poll_network() {
                        self.start_online_match();
                        return;
                    }
                    if sess.join_timed_out() {
                        timed_out = true;
                    } else if !sess.is_host {
                        let rem = 10u32.saturating_sub(sess.elapsed_secs());
                        self.online_status = format!(
                            "CONNECTING TO {}... ({}s left)  [ESC / CANCEL]",
                            self.online_join_addr, rem
                        );
                    }
                }
                if timed_out {
                    self.net_session = None;
                    self.online_status = format!(
                        "CONNECTION TIMED OUT (10s) to {}. Check IP, UDP 7777, or firewall.",
                        self.online_join_addr
                    );
                }

                // Keyboard text editing for Join IP:PORT
                if self.online_editing_addr {
                    while let Some(ch) = get_char_pressed() {
                        if ch.is_ascii_alphanumeric() || ch == '.' || ch == ':' {
                            if self.online_join_addr.len() < 28 {
                                self.online_join_addr.push(ch);
                            }
                        }
                    }
                    if is_key_pressed(KeyCode::Backspace) {
                        self.online_join_addr.pop();
                    }
                    if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Escape) || left_click {
                        self.online_editing_addr = false;
                    }
                    return;
                }

                let count = 6usize;
                if nav.nav_y != 0 {
                    self.menu_idx = ((self.menu_idx as i32 + nav.nav_y as i32).rem_euclid(count as i32)) as usize;
                    self.audio.play_step(false);
                }
                if nav.nav_x != 0 {
                    if self.menu_idx == 0 {
                        let n = ALL_FIGHTER_IDS.len();
                        let cur = ALL_FIGHTER_IDS.iter().position(|&id| id == self.player_id).unwrap_or(0);
                        let next = ((cur as i32 + nav.nav_x as i32).rem_euclid(n as i32)) as usize;
                        self.player_id = ALL_FIGHTER_IDS[next];
                        self.audio.play_step(false);
                    } else if self.menu_idx == 1 {
                        self.online_delay = ((self.online_delay as i32 + nav.nav_x as i32).clamp(0, 4)) as u32;
                        self.audio.play_step(false);
                    }
                }
                let mut mouse_confirm = false;
                if mouse_moved || left_click {
                    for i in 0..count {
                        if Self::pt_in(mx, my, 240.0, 152.0 + i as f32 * 52.0, 620.0, 42.0) {
                            if self.menu_idx != i {
                                self.menu_idx = i;
                                self.audio.play_step(false);
                            }
                            if left_click {
                                mouse_confirm = true;
                            }
                            break;
                        }
                    }
                }
                if back_pressed {
                    if self.net_session.is_some() {
                        self.net_session = None;
                        self.online_status = "Connection cancelled.".to_string();
                    } else {
                        self.screen = Screen::Title;
                        self.menu_idx = 0;
                    }
                } else if nav.confirm || mouse_confirm {
                    match self.menu_idx {
                        0 => {
                            let cur = ALL_FIGHTER_IDS.iter().position(|&id| id == self.player_id).unwrap_or(0);
                            self.player_id = ALL_FIGHTER_IDS[(cur + 1) % ALL_FIGHTER_IDS.len()];
                        }
                        1 => {
                            self.online_delay = (self.online_delay + 1) % 5;
                        }
                        2 => {
                            if self.net_session.as_ref().map(|s| s.is_host).unwrap_or(false) {
                                self.net_session = None;
                                self.online_status = "Hosting cancelled.".to_string();
                            } else {
                                match RollbackSession::host(self.online_port, self.player_id, self.online_delay) {
                                    Ok(sess) => {
                                        self.net_session = Some(sess);
                                        self.online_status = format!(
                                            "HOSTING ON UDP PORT {} — Waiting for opponent... [ESC / CANCEL]",
                                            self.online_port
                                        );
                                    }
                                    Err(e) => self.online_status = e,
                                }
                            }
                        }
                        3 => {
                            self.net_session = None;
                            self.online_editing_addr = true;
                        }
                        4 => {
                            if self.net_session.as_ref().map(|s| !s.is_host).unwrap_or(false) {
                                self.net_session = None;
                                self.online_status = "Joining cancelled.".to_string();
                            } else {
                                match RollbackSession::join(&self.online_join_addr, self.player_id, self.online_delay) {
                                    Ok(sess) => {
                                        self.net_session = Some(sess);
                                        self.online_status = format!(
                                            "CONNECTING TO {}... (10s left)  [ESC / CANCEL]",
                                            self.online_join_addr
                                        );
                                    }
                                    Err(e) => self.online_status = e,
                                }
                            }
                        }
                        5 => {
                            self.net_session = None;
                            self.screen = Screen::Title;
                            self.menu_idx = 0;
                        }
                        _ => {}
                    }
                }
            }
            Screen::MoveList => {
                if back_pressed || nav.confirm || left_click || is_key_pressed(KeyCode::M) {
                    self.screen = self.prev_screen_before_movelist;
                }
            }
            Screen::Replays => {
                let count = self.saved_replays.len() + 1; // +1 for BACK button
                let wheel = mouse_wheel().1;
                let step = if nav.nav_y != 0 {
                    nav.nav_y
                } else if wheel > 0.1 {
                    -1
                } else if wheel < -0.1 {
                    1
                } else {
                    0
                };
                if step != 0 {
                    self.menu_idx = ((self.menu_idx as i32 + step as i32).rem_euclid(count as i32)) as usize;
                    self.audio.play_step(false);
                }
                let mut mouse_confirm = false;
                if mouse_moved || left_click {
                    let max_vis = 6usize;
                    let start = self.menu_idx.saturating_sub(max_vis - 1).min(self.saved_replays.len().saturating_sub(max_vis));
                    let end = (start + max_vis).min(self.saved_replays.len());
                    for (slot, i) in (start..end).enumerate() {
                        if Self::pt_in(mx, my, 176.0, 126.0 + slot as f32 * 56.0, 748.0, 46.0) {
                            if self.menu_idx != i {
                                self.menu_idx = i;
                                self.audio.play_step(false);
                            }
                            if left_click {
                                mouse_confirm = true;
                            }
                            break;
                        }
                    }
                    let back_idx = self.saved_replays.len();
                    if Self::pt_in(mx, my, 430.0, 480.0, 240.0, 46.0) {
                        if self.menu_idx != back_idx {
                            self.menu_idx = back_idx;
                            self.audio.play_step(false);
                        }
                        if left_click {
                            mouse_confirm = true;
                        }
                    }
                }
                if back_pressed {
                    self.screen = Screen::Title;
                    self.menu_idx = 0;
                } else if nav.confirm || mouse_confirm {
                    if self.menu_idx < self.saved_replays.len() {
                        let data = self.saved_replays[self.menu_idx].data.clone();
                        self.start_replay(data);
                    } else {
                        self.screen = Screen::Title;
                        self.menu_idx = 0;
                    }
                }
            }
            Screen::Trials => {
                // 0..=11: 6 Boxers x 2 Trials (6 rows x 2 cols), 12: Back
                let count = 13usize;
                let step = if nav.nav_x != 0 {
                    nav.nav_x
                } else if nav.nav_y != 0 {
                    if self.menu_idx == 12 {
                        if nav.nav_y < 0 { -2 } else { 1 }
                    } else {
                        nav.nav_y * 2
                    }
                } else {
                    0
                };
                if step != 0 {
                    self.menu_idx = ((self.menu_idx as i32 + step as i32).rem_euclid(count as i32)) as usize;
                    self.audio.play_step(false);
                }
                let mut mouse_confirm = false;
                if mouse_moved || left_click {
                    for row in 0..6usize {
                        let ry = 112.0 + row as f32 * 64.0;
                        for col in 0..2usize {
                            let idx = row * 2 + col;
                            let rx = 250.0 + col as f32 * 392.0;
                            if Self::pt_in(mx, my, rx, ry, 376.0, 56.0) {
                                if self.menu_idx != idx {
                                    self.menu_idx = idx;
                                    self.audio.play_step(false);
                                }
                                if left_click {
                                    mouse_confirm = true;
                                }
                                break;
                            }
                        }
                    }
                    if Self::pt_in(mx, my, 430.0, 504.0, 240.0, 42.0) {
                        if self.menu_idx != 12 {
                            self.menu_idx = 12;
                            self.audio.play_step(false);
                        }
                        if left_click {
                            mouse_confirm = true;
                        }
                    }
                }
                if back_pressed {
                    self.screen = Screen::Title;
                    self.menu_idx = 5;
                } else if nav.confirm || mouse_confirm {
                    if self.menu_idx == 12 {
                        self.screen = Screen::Title;
                        self.menu_idx = 5;
                    } else {
                        let cidx = self.menu_idx / 2;
                        let vidx = self.menu_idx % 2;
                        self.start_combo_trial(cidx, vidx);
                    }
                }
            }
            Screen::Select => {
                // 0..=5: 6 Boxers (3x2 grid), 6: Back
                if is_key_pressed(KeyCode::T) || (left_click && Self::pt_in(mx, my, 760.0, 68.0, 264.0, 36.0)) {
                    self.stage = self.stage.next();
                    self.audio.play_step(false);
                }
                let count = 7usize;
                let step = if nav.nav_x != 0 { nav.nav_x } else if nav.nav_y != 0 { nav.nav_y * 3 } else { 0 };
                if step != 0 {
                    self.menu_idx = ((self.menu_idx as i32 + step as i32).rem_euclid(count as i32)) as usize;
                    self.audio.play_step(false);
                }
                let mut mouse_confirm = false;
                if mouse_moved || left_click {
                    for i in 0..6 {
                        let col = i % 3;
                        let row = i / 3;
                        let cx = 86.0 + col as f32 * 316.0;
                        let cy = 122.0 + row as f32 * 172.0;
                        if Self::pt_in(mx, my, cx, cy, 296.0, 158.0) {
                            if self.menu_idx != i {
                                self.menu_idx = i;
                                self.audio.play_step(false);
                            }
                            if left_click {
                                mouse_confirm = true;
                            }
                            break;
                        }
                    }
                    if Self::pt_in(mx, my, 430.0, 496.0, 240.0, 42.0) {
                        if self.menu_idx != 6 {
                            self.menu_idx = 6;
                            self.audio.play_step(false);
                        }
                        if left_click {
                            mouse_confirm = true;
                        }
                    }
                }
                if back_pressed {
                    if self.select_step == 1 {
                        self.select_step = 0;
                        self.menu_idx = ALL_FIGHTER_IDS.iter().position(|&id| id == self.player_id).unwrap_or(0);
                    } else {
                        self.screen = Screen::Title;
                        self.menu_idx = 0;
                    }
                } else if nav.confirm || mouse_confirm {
                    if self.menu_idx < 6 {
                        let chosen = ALL_FIGHTER_IDS[self.menu_idx];
                        if self.select_step == 0 {
                            self.player_id = chosen;
                            if self.tournament_mode {
                                self.build_tournament_roster();
                                self.enter_intro();
                            } else {
                                self.select_step = 1;
                                self.menu_idx = (self.menu_idx + 1) % 6;
                            }
                        } else {
                            self.opponent_id = chosen;
                            self.bout_index = self.menu_idx.min(OPPONENTS.len() - 1);
                            if self.training_mode {
                                self.start_bout();
                            } else {
                                self.enter_intro();
                            }
                        }
                    } else if self.select_step == 1 {
                        self.select_step = 0;
                        self.menu_idx = ALL_FIGHTER_IDS.iter().position(|&id| id == self.player_id).unwrap_or(0);
                    } else {
                        self.screen = Screen::Title;
                        self.menu_idx = 0;
                    }
                }
            }
            Screen::Intro => {
                let mouse_confirm = left_click && Self::pt_in(mx, my, 370.0, 440.0, 360.0, 54.0);
                if back_pressed {
                    self.screen = Screen::Title;
                    self.menu_idx = 0;
                } else if nav.confirm || mouse_confirm {
                    self.start_bout();
                }
            }
            Screen::Pause => {
                // Normal: 0 Resume, 1 Move List, 2 Restart Bout, 3 Settings, 4 Main Menu
                // Training: 0 Resume, 1 Move List, 2 Dummy Mode, 3 Auto-Spirit, 4 Reset Positions, 5 Settings, 6 Main Menu
                let count = if self.training_mode { 7usize } else { 5usize };
                let row_step = if self.training_mode { 44.0 } else { 54.0 };
                let row_h = if self.training_mode { 36.0 } else { 44.0 };
                let start_y = if self.training_mode { 166.0 } else { 184.0 };
                if nav.nav_y != 0 {
                    self.menu_idx = ((self.menu_idx as i32 + nav.nav_y as i32).rem_euclid(count as i32)) as usize;
                    self.audio.play_step(false);
                }
                let mut mouse_confirm = false;
                if mouse_moved || left_click {
                    for i in 0..count {
                        if Self::pt_in(mx, my, 365.0, start_y + i as f32 * row_step, 370.0, row_h) {
                            if self.menu_idx != i {
                                self.menu_idx = i;
                                self.audio.play_step(false);
                            }
                            if left_click {
                                mouse_confirm = true;
                            }
                            break;
                        }
                    }
                }
                if back_pressed {
                    self.screen = Screen::Fighting;
                } else if nav.confirm || mouse_confirm {
                    if self.training_mode {
                        match self.menu_idx {
                            0 => self.screen = Screen::Fighting,
                            1 => {
                                self.prev_screen_before_movelist = Screen::Pause;
                                self.screen = Screen::MoveList;
                            }
                            2 => self.cycle_dummy_mode(),
                            3 => {
                                self.training_auto_spirit = !self.training_auto_spirit;
                                if self.training_auto_spirit {
                                    self.player.spirit = 100.0;
                                }
                            }
                            4 => {
                                self.reset_training_positions();
                                self.screen = Screen::Fighting;
                            }
                            5 => {
                                self.prev_screen_before_settings = Screen::Pause;
                                self.screen = Screen::Settings;
                                self.settings_row = 0;
                            }
                            6 => {
                                self.training_mode = false;
                                self.tutorial_mode = false;
                                self.trial_mode = false;
                                self.show_frame_data = false;
                                self.net_session = None;
                                self.screen = Screen::Title;
                                self.menu_idx = 0;
                            }
                            _ => {}
                        }
                    } else {
                        match self.menu_idx {
                            0 => self.screen = Screen::Fighting,
                            1 => {
                                self.prev_screen_before_movelist = Screen::Pause;
                                self.screen = Screen::MoveList;
                            }
                            2 => {
                                if self.net_session.is_none() {
                                    self.start_bout();
                                } else {
                                    self.screen = Screen::Fighting;
                                }
                            }
                            3 => {
                                self.prev_screen_before_settings = Screen::Pause;
                                self.screen = Screen::Settings;
                                self.settings_row = 0;
                            }
                            4 => {
                                self.net_session = None;
                                self.local_2p_mode = false;
                                self.screen = Screen::Title;
                                self.menu_idx = 0;
                            }
                            _ => {}
                        }
                    }
                }
            }
            Screen::Settings => {
                // Rows 0..=11:
                // 0: Display Mode (Windowed / Fullscreen)
                // 1: Audio SFX (ON / OFF)
                // 2..=10: 9 Action Bindings (col 0 = Keyboard, col 1 = Controller)
                // 11: Reset Defaults | Back
                let rows = 12usize;
                if nav.nav_y != 0 {
                    self.settings_row = ((self.settings_row as i32 + nav.nav_y as i32).rem_euclid(rows as i32)) as usize;
                    self.audio.play_step(false);
                }
                if nav.nav_x != 0 {
                    self.settings_col = 1 - self.settings_col;
                    self.audio.play_step(false);
                }
                let mut mouse_confirm = false;
                if mouse_moved || left_click {
                    if Self::pt_in(mx, my, 168.0, 104.0, 764.0, 34.0) {
                        if self.settings_row != 0 { self.settings_row = 0; self.audio.play_step(false); }
                        if left_click { mouse_confirm = true; }
                    } else if Self::pt_in(mx, my, 168.0, 144.0, 376.0, 34.0) {
                        if self.settings_row != 1 || self.settings_col != 0 {
                            self.settings_row = 1; self.settings_col = 0; self.audio.play_step(false);
                        }
                        if left_click { mouse_confirm = true; }
                    } else if Self::pt_in(mx, my, 556.0, 144.0, 376.0, 34.0) {
                        if self.settings_row != 1 || self.settings_col != 1 {
                            self.settings_row = 1; self.settings_col = 1; self.audio.play_step(false);
                        }
                        if left_click { mouse_confirm = true; }
                    } else if Self::pt_in(mx, my, 168.0, 514.0, 340.0, 38.0) {
                        if self.settings_row != 11 || self.settings_col != 0 {
                            self.settings_row = 11; self.settings_col = 0; self.audio.play_step(false);
                        }
                        if left_click { mouse_confirm = true; }
                    } else if Self::pt_in(mx, my, 592.0, 514.0, 340.0, 38.0) {
                        if self.settings_row != 11 || self.settings_col != 1 {
                            self.settings_row = 11; self.settings_col = 1; self.audio.play_step(false);
                        }
                        if left_click { mouse_confirm = true; }
                    } else {
                        for i in 0..ALL_ACTIONS.len() {
                            let row = i + 2;
                            let ry = 208.0 + i as f32 * 33.0;
                            if Self::pt_in(mx, my, 460.0, ry + 2.0, 200.0, 27.0) {
                                if self.settings_row != row || self.settings_col != 0 {
                                    self.settings_row = row; self.settings_col = 0; self.audio.play_step(false);
                                }
                                if left_click { mouse_confirm = true; }
                                break;
                            } else if Self::pt_in(mx, my, 680.0, ry + 2.0, 240.0, 27.0) {
                                if self.settings_row != row || self.settings_col != 1 {
                                    self.settings_row = row; self.settings_col = 1; self.audio.play_step(false);
                                }
                                if left_click { mouse_confirm = true; }
                                break;
                            }
                        }
                    }
                }
                if back_pressed {
                    self.screen = self.prev_screen_before_settings;
                } else if nav.confirm || mouse_confirm {
                    match self.settings_row {
                        0 => {
                            let next = !self.input.settings.fullscreen;
                            self.input.set_fullscreen_mode(next);
                        }
                        1 => {
                            if self.settings_col == 0 {
                                self.audio.muted = !self.audio.muted;
                                self.input.settings.muted = self.audio.muted;
                                self.audio.set_bgm_muted(self.audio.bgm_muted);
                            } else {
                                let next = !self.audio.bgm_muted;
                                self.audio.set_bgm_muted(next);
                                self.input.settings.bgm_muted = next;
                            }
                            self.input.save_settings();
                        }
                        2..=10 => {
                            self.listening_rebind = Some((self.settings_row - 2, self.settings_col));
                        }
                        11 => {
                            if self.settings_col == 0 {
                                self.input.reset_defaults();
                                self.audio.muted = false;
                            } else {
                                self.screen = self.prev_screen_before_settings;
                            }
                        }
                        _ => {}
                    }
                }
            }
            Screen::Result => {
                // Keep polling peer while on Result screen for instant Online Rematch!
                if let Some(sess) = &mut self.net_session {
                    if !sess.local_rematch
                        && (is_key_pressed(KeyCode::Tab)
                            || (left_click && Self::pt_in(mx, my, 360.0, 294.0, 380.0, 38.0)))
                    {
                        sess.cycle_local_fighter();
                        self.audio.play_step(false);
                    }
                    if sess.poll_network() {
                        self.start_online_match();
                        return;
                    }
                }

                let has_next = self.last_player_won
                    && self.tournament_mode
                    && self.bout_index + 1 < self.tournament_roster.len();
                let count = if has_next { 4usize } else { 3usize };
                let step = if nav.nav_x != 0 { nav.nav_x } else { nav.nav_y };
                if step != 0 {
                    self.menu_idx = ((self.menu_idx as i32 + step as i32).rem_euclid(count as i32)) as usize;
                    self.audio.play_step(false);
                }
                let mut mouse_confirm = false;
                if mouse_moved || left_click {
                    let bw = 166.0;
                    let gap = 14.0;
                    let total_w = count as f32 * bw + (count as f32 - 1.0) * gap;
                    let start_x = (VIRTUAL_W - total_w) * 0.5;
                    for i in 0..count {
                        if Self::pt_in(mx, my, start_x + i as f32 * (bw + gap), 356.0, bw, 52.0) {
                            if self.menu_idx != i {
                                self.menu_idx = i;
                                self.audio.play_step(false);
                            }
                            if left_click {
                                mouse_confirm = true;
                            }
                            break;
                        }
                    }
                }
                if back_pressed {
                    self.net_session = None;
                    self.screen = Screen::Title;
                    self.menu_idx = 0;
                } else if nav.confirm || mouse_confirm {
                    let action = if has_next { self.menu_idx } else { self.menu_idx + 1 };
                    match action {
                        0 => {
                            self.bout_index += 1;
                            if let Some(&next_opp) = self.tournament_roster.get(self.bout_index) {
                                self.opponent_id = next_opp;
                            }
                            self.enter_intro();
                        }
                        1 => {
                            if let Some(sess) = &mut self.net_session {
                                sess.request_rematch();
                                if sess.poll_network() {
                                    self.start_online_match();
                                }
                            } else {
                                self.start_bout();
                            }
                        }
                        2 => {
                            if let Some(path) = self.replay_recorder.save_latest() {
                                self.status_toast = Some((format!("Saved Replay: {path}"), 3.5));
                            }
                        }
                        3 => {
                            self.net_session = None;
                            self.screen = Screen::Title;
                            self.menu_idx = 0;
                        }
                        _ => {}
                    }
                }
            }
            Screen::Fighting => {}
        }
    }

    /// Atlas-safe text renderer using TWO independent NotoSansJP Font atlases:
    /// - `jp_font` strictly at 22px (UI text)
    /// - `jp_font_big` strictly at 34px (large headers & manga SFX popups)
    /// Each atlas stays well under 50% of Macroquad 0.4's 512x512 limit, preventing
    /// Macroquad's broken atlas-resize black-box text corruption permanently.
    fn txt(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        let (font_opt, base): (Option<&Font>, u16) = if size >= 34.0 {
            (self.jp_font_big.as_ref().or(self.jp_font.as_ref()), 34)
        } else {
            (self.jp_font.as_ref(), 22)
        };
        if let Some(font) = font_opt {
            let scale = (size * 0.88) / base as f32;
            draw_text_ex(
                text,
                x,
                y,
                TextParams {
                    font: Some(font),
                    font_size: base,
                    font_scale: scale,
                    color,
                    ..Default::default()
                },
            );
        } else {
            let base: u16 = 20;
            draw_text_ex(
                text,
                x,
                y,
                TextParams {
                    font: None,
                    font_size: base,
                    font_scale: size / base as f32,
                    color,
                    ..Default::default()
                },
            );
        }
    }

    // =========================================================================
    // HARDWARE-ACCELERATED 2D RENDERER
    // =========================================================================
    fn draw(&self) {
        clear_background(Color::new(0.08, 0.08, 0.10, 1.0));

        // Maintain crisp 1100x600 virtual aspect ratio inside any window/fullscreen size!
        let sw = screen_width();
        let sh = screen_height();
        let scale = (sw / VIRTUAL_W).min(sh / VIRTUAL_H);
        let view_w = VIRTUAL_W * scale;
        let view_h = VIRTUAL_H * scale;
        let vp_x = ((sw - view_w) * 0.5) as i32;
        let vp_y = ((sh - view_h) * 0.5) as i32;

        // 1. World Camera (with dynamic pocket zoom & screen shake; negative Y zoom for screen-space Y-down!)
        let sx = if self.shake > 0.2 { gen_range(-self.shake, self.shake) } else { 0.0 };
        let sy = if self.shake > 0.2 { gen_range(-self.shake, self.shake) } else { 0.0 };

        let mut world_cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, VIRTUAL_W, VIRTUAL_H));
        world_cam.viewport = Some((vp_x, vp_y, view_w as i32, view_h as i32));
        world_cam.target = vec2(self.cam_x + sx, 395.0 - (395.0 - VIRTUAL_H * 0.5) / self.cam_zoom + sy);
        world_cam.zoom = vec2(2.0 * self.cam_zoom / VIRTUAL_W, 2.0 * self.cam_zoom / VIRTUAL_H);
        set_camera(&world_cam);

        self.draw_arena();

        // Draw downed fighter on mat first, otherwise attacking fighter in front
        if self.opponent.state == FighterState::Down
            || (self.player.state == FighterState::Attack
                && self.opponent.state != FighterState::Attack
                && self.player.state != FighterState::Down)
        {
            self.draw_fighter(&self.opponent);
            self.draw_fighter(&self.player);
        } else {
            self.draw_fighter(&self.player);
            self.draw_fighter(&self.opponent);
        }

        self.draw_effects();
        if self.show_frame_data && self.screen == Screen::Fighting {
            self.draw_hitbox_debug(&self.player);
            self.draw_hitbox_debug(&self.opponent);
        }

        // 2. Fixed Screen-Space HUD & Menus Camera (Y-down!)
        let mut ui_cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, VIRTUAL_W, VIRTUAL_H));
        ui_cam.zoom.y = -ui_cam.zoom.y;
        ui_cam.viewport = Some((vp_x, vp_y, view_w as i32, view_h as i32));
        set_camera(&ui_cam);

        if self.speed_lines_timer > 0.0 {
            self.draw_speed_lines((self.speed_lines_timer * 2.0).min(1.0));
        }

        if self.invert_timer > 0.0 {
            draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(1.0, 1.0, 1.0, 0.72));
        }

        if let Some(ci) = &self.cut_in {
            self.draw_cut_in(ci);
        }

        self.draw_hud();
        if self.show_frame_data && self.screen == Screen::Fighting {
            self.draw_frame_meter();
        }
        if self.training_mode && self.screen == Screen::Fighting {
            if self.tutorial_mode {
                self.draw_tutorial_hud();
            } else if self.trial_mode {
                self.draw_trial_hud();
                self.draw_combo_stats_box();
            } else {
                self.draw_training_hud();
                self.draw_input_history();
                self.draw_combo_stats_box();
            }
        }
        if let Some(sess) = &self.net_session {
            if self.screen == Screen::Fighting {
                self.draw_netcode_hud(sess);
            }
        }
        if let Some(rp) = &self.replay_player {
            if self.screen == Screen::Fighting {
                self.draw_replay_hud(rp);
            }
        }
        if self.down.active && self.screen == Screen::Fighting {
            self.draw_down_overlay();
        }
        if self.banner_timer > 0.0 && self.screen == Screen::Fighting {
            self.draw_banner();
        }

        match self.screen {
            Screen::Title => self.draw_title_overlay(),
            Screen::Select => self.draw_select_overlay(),
            Screen::Trials => self.draw_trials_overlay(),
            Screen::Online => self.draw_online_overlay(),
            Screen::Replays => self.draw_replays_overlay(),
            Screen::Intro => self.draw_intro_overlay(),
            Screen::Pause => self.draw_pause_overlay(),
            Screen::MoveList => self.draw_movelist_overlay(),
            Screen::Settings => self.draw_settings_overlay(),
            Screen::Result => self.draw_result_overlay(),
            Screen::Fighting => {}
        }

        // Crisp manga page border
        draw_rectangle_lines(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, 8.0, INK);

        if let Some((msg, _)) = &self.status_toast {
            draw_rectangle(140.0, VIRTUAL_H - 42.0, VIRTUAL_W - 280.0, 30.0, INK);
            self.txt(msg, 155.0, VIRTUAL_H - 22.0, 18.0, GOLD);
        }

        set_default_camera();
    }

    fn draw_arena(&self) {
        let stage_key = match self.stage {
            StageId::KorakuenHall => "korakuen",
            StageId::KamogawaGym => "kamogawa",
            StageId::OsakaArena => "osaka",
        };
        if let Some(bg) = self.sprites.get_stage(stage_key) {
            draw_texture_ex(
                bg,
                0.0,
                0.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(VIRTUAL_W, VIRTUAL_H)),
                    ..Default::default()
                },
            );
            // Still draw the live physics ring ropes over the painted background!
            let x0 = 74.0;
            let x1 = VIRTUAL_W - 74.0;
            let segs = 16usize;
            let wave_amp = self.rope_impulse * self.rope_phase.sin();
            for (ri, ry) in [310.0, 364.0, 418.0].iter().enumerate() {
                let phase_mult = if ri == 1 { 1.15 } else { 0.85 };
                for s in 0..segs {
                    let t0 = s as f32 / segs as f32;
                    let t1 = (s + 1) as f32 / segs as f32;
                    let px0 = x0 + (x1 - x0) * t0;
                    let px1 = x0 + (x1 - x0) * t1;
                    let py0 = ry + (t0 * std::f32::consts::PI).sin() * wave_amp * phase_mult;
                    let py1 = ry + (t1 * std::f32::consts::PI).sin() * wave_amp * phase_mult;
                    draw_line(px0, py0, px1, py1, 7.0, INK);
                    draw_line(px0, py0 - 0.8, px1, py1 - 0.8, 2.8, PAPER);
                }
            }
            return;
        }
        match self.stage {
            StageId::KorakuenHall => {
                // Dark arena upper
                draw_rectangle(0.0, 0.0, VIRTUAL_W, 360.0, Color::new(0.07, 0.07, 0.09, 1.0));
                for bx in [210.0, 550.0, 890.0] {
                    draw_triangle(vec2(bx - 32.0, 0.0), vec2(bx + 32.0, 0.0), vec2(bx + 210.0, 455.0), Color::new(0.96, 0.94, 0.89, 0.08));
                    draw_triangle(vec2(bx - 32.0, 0.0), vec2(bx + 210.0, 455.0), vec2(bx - 210.0, 455.0), Color::new(0.96, 0.94, 0.89, 0.08));
                }
                draw_rectangle(350.0, 114.0, 400.0, 38.0, PAPER);
                draw_rectangle_lines(350.0, 114.0, 400.0, 38.0, 3.5, INK);
                self.txt("後楽園ホール  •  KORAKUEN HALL", 372.0, 140.0, 22.0, INK);

                // Crowd silhouettes
                let bob = (self.sim_time * 4.5).sin() * 2.0;
                let mut cx = 14.0;
                while cx < VIRTUAL_W {
                    let h = 20.0 + ((cx as i32 * 29) % 22) as f32;
                    let y = 342.0 - h + if (cx as i32) % 48 == 0 { bob } else { -bob };
                    draw_circle(cx, y, 8.5, INK);
                    draw_rectangle(cx - 11.0, y + 6.0, 22.0, 42.0, INK);
                    cx += 24.0;
                }
                draw_rectangle(0.0, 355.0, VIRTUAL_W, 112.0, PAPER);
            }
            StageId::KamogawaGym => {
                // Warm timber gym interior & sunlit windows
                draw_rectangle(0.0, 0.0, VIRTUAL_W, 360.0, Color::new(0.22, 0.16, 0.12, 1.0));
                // Wooden ceiling rafters
                for rx in [140.0, 340.0, 550.0, 760.0, 960.0] {
                    draw_rectangle(rx - 10.0, 0.0, 20.0, 355.0, Color::new(0.15, 0.10, 0.07, 1.0));
                }
                // Sunlit gym windows
                for wx in [175.0, 610.0, 810.0] {
                    draw_rectangle(wx, 105.0, 130.0, 120.0, Color::new(0.95, 0.90, 0.76, 0.85));
                    draw_rectangle_lines(wx, 105.0, 130.0, 120.0, 4.0, INK);
                    draw_line(wx + 65.0, 105.0, wx + 65.0, 225.0, 3.0, INK);
                    draw_line(wx, 165.0, wx + 130.0, 165.0, 3.0, INK);
                }
                // Hanging heavy punching bags swaying gently
                let sway = (self.sim_time * 1.8).sin() * 5.0;
                for bx in [115.0, 985.0] {
                    draw_line(bx, 0.0, bx + sway, 170.0, 3.0, INK);
                    draw_rectangle(bx - 18.0 + sway, 170.0, 36.0, 118.0, Color::new(0.58, 0.14, 0.14, 1.0));
                    draw_rectangle_lines(bx - 18.0 + sway, 170.0, 36.0, 118.0, 3.0, INK);
                }
                // Kamogawa Gym calligraphy sign
                draw_rectangle(335.0, 114.0, 430.0, 38.0, Color::new(0.94, 0.88, 0.72, 1.0));
                draw_rectangle_lines(335.0, 114.0, 430.0, 38.0, 3.5, INK);
                self.txt("鴨川ボクシングジム  •  KAMOGAWA GYM", 350.0, 140.0, 21.0, INK);
                draw_rectangle(0.0, 355.0, VIRTUAL_W, 112.0, Color::new(0.91, 0.85, 0.74, 1.0));
            }
            StageId::OsakaArena => {
                // Fiery Osaka Prefectural Gym (Naniwa Tiger home turf!)
                draw_rectangle(0.0, 0.0, VIRTUAL_W, 360.0, Color::new(0.11, 0.05, 0.06, 1.0));
                for bx in [190.0, 550.0, 910.0] {
                    draw_triangle(vec2(bx - 36.0, 0.0), vec2(bx + 36.0, 0.0), vec2(bx + 220.0, 455.0), Color::new(0.98, 0.65, 0.12, 0.11));
                    draw_triangle(vec2(bx - 36.0, 0.0), vec2(bx + 220.0, 455.0), vec2(bx - 220.0, 455.0), Color::new(0.98, 0.65, 0.12, 0.11));
                }
                draw_rectangle(335.0, 114.0, 430.0, 38.0, Color::new(0.12, 0.10, 0.10, 1.0));
                draw_rectangle_lines(335.0, 114.0, 430.0, 38.0, 3.5, GOLD);
                self.txt("大阪府立体育会館  •  OSAKA ARENA", 360.0, 140.0, 22.0, GOLD);

                // Roaring Osaka crowd
                let bob = (self.sim_time * 6.0).sin() * 2.5;
                let mut cx = 14.0;
                while cx < VIRTUAL_W {
                    let h = 22.0 + ((cx as i32 * 31) % 24) as f32;
                    let y = 342.0 - h + if (cx as i32) % 48 == 0 { bob } else { -bob };
                    draw_circle(cx, y, 8.5, Color::new(0.16, 0.07, 0.08, 1.0));
                    draw_rectangle(cx - 11.0, y + 6.0, 22.0, 42.0, Color::new(0.16, 0.07, 0.08, 1.0));
                    cx += 24.0;
                }
                draw_rectangle(0.0, 355.0, VIRTUAL_W, 112.0, Color::new(0.97, 0.92, 0.82, 1.0));
            }
        }

        let mut gy = 364.0;
        while gy < 462.0 {
            draw_line(0.0, gy, VIRTUAL_W, gy, 1.2, Color::new(0.06, 0.06, 0.08, 0.14));
            gy += 10.0;
        }

        // Ring mat & apron
        let mat_col = match self.stage {
            StageId::KamogawaGym => Color::new(0.92, 0.88, 0.78, 1.0),
            StageId::OsakaArena => Color::new(0.97, 0.93, 0.85, 1.0),
            StageId::KorakuenHall => PAPER,
        };
        draw_rectangle(0.0, 464.0, VIRTUAL_W, 76.0, mat_col);
        draw_ellipse_lines(VIRTUAL_W * 0.5, 502.0, 130.0, 17.0, 0.0, 2.5, Color::new(0.06, 0.06, 0.08, 0.22));
        draw_line(0.0, 464.0, VIRTUAL_W, 464.0, 4.0, INK);
        draw_rectangle(0.0, 538.0, VIRTUAL_W, VIRTUAL_H - 538.0, INK);
        draw_rectangle(0.0, 538.0, VIRTUAL_W, 6.0, if self.stage == StageId::OsakaArena { GOLD } else { Color::new(0.90, 0.86, 0.78, 1.0) });

        // Corner posts
        let left_post = if self.stage == StageId::OsakaArena { GOLD } else { CRIMSON };
        let right_post = if self.stage == StageId::KamogawaGym { Color::new(0.35, 0.24, 0.16, 1.0) } else { Color::new(0.12, 0.22, 0.48, 1.0) };
        draw_rectangle(55.0, 270.0, 26.0, 198.0, left_post);
        draw_rectangle_lines(55.0, 270.0, 26.0, 198.0, 4.0, INK);
        draw_rectangle(VIRTUAL_W - 81.0, 270.0, 26.0, 198.0, right_post);
        draw_rectangle_lines(VIRTUAL_W - 81.0, 270.0, 26.0, 198.0, 4.0, INK);

        // 3 Physics-Animated Ring Ropes (flex & vibrate on Rope Bounce & Knockdowns!)
        let x0 = 74.0;
        let x1 = VIRTUAL_W - 74.0;
        let segs = 16usize;
        let wave_amp = self.rope_impulse * self.rope_phase.sin();
        for (ri, ry) in [310.0, 364.0, 418.0].iter().enumerate() {
            let phase_mult = if ri == 1 { 1.15 } else { 0.85 };
            for s in 0..segs {
                let t0 = s as f32 / segs as f32;
                let t1 = (s + 1) as f32 / segs as f32;
                let px0 = x0 + (x1 - x0) * t0;
                let px1 = x0 + (x1 - x0) * t1;
                let py0 = ry + (t0 * std::f32::consts::PI).sin() * wave_amp * phase_mult;
                let py1 = ry + (t1 * std::f32::consts::PI).sin() * wave_amp * phase_mult;
                draw_line(px0, py0, px1, py1, 7.0, INK);
                draw_line(px0, py0 - 0.8, px1, py1 - 0.8, 2.8, PAPER);
            }
        }
    }

    fn choose_pose(&self, f: &Fighter) -> Pose {
        match f.state {
            FighterState::Down => Pose::Down,
            FighterState::Victory => Pose::Victory,
            FighterState::Hitstun => {
                if f.dizzy_stunned || f.guard_crushed {
                    Pose::DizzyStun
                } else {
                    Pose::Hitstun
                }
            }
            FighterState::Guard | FighterState::Blockstun => {
                if f.guard_low { Pose::BodyGuard } else { Pose::Guard }
            }
            FighterState::Weave => {
                if f.weave_is_pivot { Pose::SuperWeave } else { Pose::Guard }
            }
            FighterState::Walk => {
                let s = f.walk_cycle.sin();
                if f.walk_dir < 0 {
                    if s > 0.15 { Pose::WalkB } else { Pose::WalkA }
                } else if s < -0.55 {
                    Pose::WalkB
                } else {
                    Pose::WalkA
                }
            }
            FighterState::Attack => {
                if let Some(mid) = f.current_move {
                    let mv = get_move(mid);
                    match f.move_phase {
                        MovePhase::Startup => {
                            if mid == MoveId::Dempsey && self.sprites.has_pose(f.config.id, Pose::Dempsey1) {
                                match ((f.anim_time * 14.0) as usize) % 4 {
                                    0 => Pose::Dempsey1,
                                    1 => Pose::Dempsey2,
                                    2 => Pose::SuperWeave,
                                    _ => Pose::Dempsey3,
                                }
                            } else if mid.is_barrage() {
                                Pose::DempseyBobL
                            } else if mid == MoveId::Clinch {
                                Pose::ClinchWindup
                            } else if mid == MoveId::Gazelle {
                                Pose::GazelleCoil
                            } else if mid == MoveId::Liver {
                                Pose::LiverWindup
                            } else if matches!(mid, MoveId::Jab | MoveId::BodyJab) {
                                Pose::JabWindup
                            } else {
                                Pose::Idle
                            }
                        }
                        MovePhase::Active => {
                            if mid == MoveId::Dempsey && self.sprites.has_pose(f.config.id, Pose::Dempsey1) {
                                match ((f.anim_time * 16.0) as usize) % 8 {
                                    0 => Pose::Dempsey2,
                                    1 => Pose::Dempsey7,
                                    2 => Pose::Dempsey5,
                                    3 => Pose::SuperWeave,
                                    4 => Pose::Dempsey6,
                                    5 => Pose::Dempsey4,
                                    6 => Pose::Heavy,
                                    _ => Pose::Dempsey8,
                                }
                            } else if mid.is_barrage() {
                                if self.sprites.has_pose(f.config.id, Pose::DempseyBobL) {
                                    match ((f.anim_time * 16.0) as usize) % 4 {
                                        0 => Pose::DempseyBobL,
                                        1 => Pose::DempseyHookL,
                                        2 => Pose::DempseyHookR,
                                        _ => Pose::Heavy,
                                    }
                                } else if (f.anim_time * 28.0).sin() >= 0.0 {
                                    Pose::Heavy
                                } else {
                                    Pose::Jab
                                }
                            } else if mv.height == MoveHeight::Clinch {
                                Pose::Clinch
                            } else if mid == MoveId::BodyJab {
                                Pose::BodyJabExt
                            } else if mv.height == MoveHeight::Body {
                                Pose::BodyBlow
                            } else if mid == MoveId::Gazelle {
                                let p = (1.0 - f.move_timer / mv.active().max(0.01)).clamp(0.0, 1.0);
                                if p < 0.55 { Pose::GazelleLaunch } else { Pose::Signature }
                            } else if matches!(
                                mid,
                                MoveId::FlickerJab
                                    | MoveId::JoltCounter
                                    | MoveId::Smash
                                    | MoveId::WhiteFang
                                    | MoveId::HienFang
                                    | MoveId::ChampCross
                                    | MoveId::BeetleUpper
                            ) {
                                Pose::Signature
                            } else if mid == MoveId::Jab {
                                Pose::Jab
                            } else {
                                Pose::Heavy
                            }
                        }
                        MovePhase::Recovery => {
                            let p = (1.0 - f.move_timer / mv.recovery().max(0.01)).clamp(0.0, 1.0);
                            if mid.is_barrage() {
                                Pose::DempseyBobL
                            } else if mid == MoveId::Clinch {
                                if p < 0.65 { Pose::Clinch } else { Pose::ClinchWindup }
                            } else if mid == MoveId::Gazelle {
                                if p < 0.72 { Pose::GazelleFollow } else { Pose::Idle }
                            } else if mid == MoveId::Liver {
                                if p < 0.68 { Pose::LiverFollow } else { Pose::LiverWindup }
                            } else if matches!(mid, MoveId::Jab | MoveId::BodyJab) {
                                if p < 0.68 { Pose::JabRecoil } else { Pose::JabWindup }
                            } else if mv.height == MoveHeight::Body {
                                Pose::BodyBlow
                            } else if matches!(
                                mid,
                                MoveId::FlickerJab
                                    | MoveId::JoltCounter
                                    | MoveId::Smash
                                    | MoveId::WhiteFang
                                    | MoveId::HienFang
                                    | MoveId::ChampCross
                                    | MoveId::BeetleUpper
                            ) {
                                Pose::Signature
                            } else {
                                Pose::Heavy
                            }
                        }
                        MovePhase::None => Pose::Idle,
                    }
                } else {
                    Pose::Heavy
                }
            }
            _ => Pose::Idle,
        }
    }

    fn draw_fighter_sprite(&self, f: &Fighter, x: f32, y: f32, ghost_alpha: Option<f32>) {
        let pose = self.choose_pose(f);
        let Some(sprite) = self.sprites.get_pose(f.config.id, pose) else { return };
        let Some(base_idle) = self.sprites.get_pose(f.config.id, Pose::Idle) else { return };

        let is_down = pose == Pose::Down;
        // Uniform scale anchored to idle height!
        let scale = (212.0 * f.config.height_scale) / base_idle.h;
        let mut draw_w = sprite.w * scale;
        let mut draw_h = sprite.h * scale;
        let mut offset_x = 0.0;
        let mut offset_y = 0.0;

        if is_down {
            // Rest downed boxers cleanly on the ring floor plane (Sendo's lower glove/boot extends below his torso)
            offset_y = if f.config.id == FighterId::Sendo { 22.0 } else { 6.0 };
        } else {
            let breathe = (f.anim_time * 7.2).sin() * 0.018;
            draw_h *= 1.0 + breathe;
            draw_w *= 1.0 - breathe * 0.55;

            if f.state == FighterState::Walk {
                let hop = f.walk_cycle.sin().abs();
                offset_y = if f.walk_dir < 0 { -hop * 6.5 } else { -hop * 9.0 };
                offset_x = if f.walk_dir > 0 { 4.5 * hop } else { -3.5 * hop };
                draw_h *= 1.0 - hop * 0.025;
                draw_w *= 1.0 + hop * 0.02;
            } else if f.state == FighterState::Blockstun {
                let recoil = (f.state_timer / 0.25).clamp(0.0, 1.0);
                draw_w *= 1.0 - 0.07 * recoil;
                draw_h *= 1.0 + 0.05 * recoil;
                offset_x = -12.0 * recoil;
            } else if f.is_guarding() && f.guard_low && !self.sprites.has_pose(f.config.id, Pose::BodyGuard) {
                draw_h *= 0.87;
                draw_w *= 1.06;
                offset_y = 6.0;
            } else if f.state == FighterState::Weave {
                if f.weave_is_pivot {
                    let total = (24.0 * FRAME).max(0.01);
                    let u = (1.0 - f.state_timer / total).clamp(0.0, 1.0);
                    let dip = (u * std::f32::consts::PI).sin();
                    let has_sw = self.sprites.has_pose(f.config.id, Pose::SuperWeave);
                    draw_h *= 1.0 - if has_sw { 0.08 } else { 0.28 } * dip;
                    draw_w *= 1.0 + if has_sw { 0.06 } else { 0.18 } * dip;
                    offset_x = (f.weave_dir * f.facing) * 24.0 * dip;
                    offset_y = if has_sw { 6.0 } else { 22.0 } * dip;
                } else {
                    let total = (f.config.weave_dur_f * FRAME).max(0.01);
                    let u = (1.0 - f.state_timer / total).clamp(0.0, 1.0);
                    let dip = (u * std::f32::consts::PI).sin();
                    draw_h *= 1.0 - 0.16 * dip;
                    draw_w *= 1.0 + 0.09 * dip;
                    offset_x = (f.weave_dir * f.facing) * 16.0 * dip;
                    offset_y = 8.0 * dip;
                }
            } else if f.state == FighterState::Attack {
                let mv_opt = f.current_move.map(get_move);
                let is_heavy = mv_opt.map(|m| m.hit_type != HitType::Light).unwrap_or(false);
                match f.move_phase {
                        MovePhase::Startup => {
                            if f.current_move == Some(MoveId::Dempsey) {
                                // Clean ground-anchored crouch bob synced to dedicated Dempsey sprites
                                offset_y = 6.0;
                            } else {
                                let dur = mv_opt.map(|m| m.startup()).unwrap_or(0.15).max(0.01);
                                let p = (1.0 - f.move_timer / dur).clamp(0.0, 1.0);
                                let coil = p * p;
                                let amt = if is_heavy { 1.0 } else { 0.55 };
                                draw_h *= 1.0 - 0.065 * coil * amt;
                                draw_w *= 1.0 - 0.04 * coil * amt;
                                offset_x = -13.0 * coil * amt;
                                offset_y = 4.0 * coil * amt;
                            }
                        }
                        MovePhase::Active => {
                            if f.current_move == Some(MoveId::Dempsey) {
                                // Clean ground-anchored subtle forward drive (sprites carry the full animation!)
                                offset_x = 6.0;
                                offset_y = 4.0;
                            } else if f.current_move.map(|m| m.is_barrage()).unwrap_or(false) {
                                let sway = (f.anim_time * 28.0).sin();
                                offset_x = sway * 26.0;
                                draw_h *= 0.92 + (f.anim_time * 28.0).cos().abs() * 0.07;
                                draw_w *= 1.05;
                            } else {
                            let dur = mv_opt.map(|m| m.active()).unwrap_or(0.08).max(0.01);
                            let snap = (f.move_timer / dur).clamp(0.0, 1.0).powf(0.5);
                            let amt = if is_heavy { 1.0 } else { 0.6 };
                            let is_body_atk = mv_opt.map(|m| m.height == MoveHeight::Body).unwrap_or(false);
                            if is_body_atk && !self.sprites.has_pose(f.config.id, Pose::BodyBlow) {
                                draw_h *= 0.88;
                                offset_y = 8.0;
                            }
                            offset_x = 16.0 * snap * amt;
                            draw_w *= 1.0 + 0.095 * snap * amt;
                            draw_h *= 1.0 - 0.045 * snap * amt;
                        }
                    }
                    MovePhase::Recovery => {
                        let dur = mv_opt.map(|m| m.recovery()).unwrap_or(0.25).max(0.01);
                        let rem = (f.move_timer / dur).clamp(0.0, 1.0);
                        let ease = rem * rem;
                        let amt = if is_heavy { 1.0 } else { 0.5 };
                        offset_x = 8.0 * ease * amt;
                        draw_w *= 1.0 + 0.04 * ease * amt;
                        draw_h *= 1.0 - 0.02 * ease * amt;
                    }
                    MovePhase::None => {}
                }
            } else if f.state == FighterState::Hitstun {
                let recoil = (f.state_timer / 0.35).clamp(0.0, 1.0).powf(0.65);
                offset_x = -18.0 * recoil;
                draw_w *= 1.0 - 0.09 * recoil;
                draw_h *= 1.0 + 0.06 * recoil;
            }
        }

        // Ground shadow
        if ghost_alpha.is_none() {
            draw_ellipse(x, y + 6.0, if is_down { 80.0 } else { 52.0 }, 11.0, 0.0, Color::new(0.06, 0.06, 0.08, 0.35));
        }

        let down_flip = is_down && matches!(f.config.id, FighterId::Sendo | FighterId::Mashiba);
        let flip_x = (f.facing < 0.0) ^ down_flip;
        let anchor_shift = if matches!(pose, Pose::Jab | Pose::Heavy) {
            draw_w * 0.06 * f.facing
        } else {
            0.0
        };

        let dx = x + offset_x * f.facing + anchor_shift - draw_w * 0.5;
        let dy = y + 8.0 + offset_y - draw_h;

        let (tex, tint) = if let Some(a) = ghost_alpha {
            if f.current_move == Some(MoveId::Dempsey) && f.state == FighterState::Attack {
                (&sprite.tex, Color::new(0.32, 0.58, 1.0, a))
            } else {
                (&sprite.ghost, Color::new(1.0, 1.0, 1.0, a))
            }
        } else if f.flash_timer > 0.0 {
            (&sprite.flash, WHITE)
        } else {
            (&sprite.tex, WHITE)
        };

        draw_texture_ex(
            tex,
            dx,
            dy,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(draw_w, draw_h)),
                flip_x,
                ..Default::default()
            },
        );

        // Cancel-confirm golden spark!
        if f.cancel_flash_timer > 0.0 && ghost_alpha.is_none() {
            draw_circle(x + f.facing * 26.0, y - draw_h * 0.65, 14.0, Color::new(0.98, 0.80, 0.08, 0.85));
        }

        // Sprite-budget-smart silhouette cues (High Guard vs Body Guard, Overhead Glint, Clinch Break Ring!)
        if ghost_alpha.is_none() && !is_down {
            if f.is_guarding() {
                let gx = x + f.facing * 26.0;
                if f.guard_low {
                    // Amber rib/torso Body-Guard bracket
                    let gy = y - draw_h * 0.44;
                    draw_rectangle(gx - 5.0, gy - 22.0, 10.0, 44.0, Color::new(0.96, 0.62, 0.04, 0.72));
                    draw_rectangle_lines(gx - 5.0, gy - 22.0, 10.0, 44.0, 2.0, INK);
                } else {
                    // Ice-blue head-level High-Guard bracket
                    let gy = y - draw_h * 0.76;
                    draw_rectangle(gx - 5.0, gy - 20.0, 10.0, 40.0, Color::new(0.22, 0.74, 0.97, 0.70));
                    draw_rectangle_lines(gx - 5.0, gy - 20.0, 10.0, 40.0, 2.0, INK);
                }
            } else if f.state == FighterState::Attack {
                if let Some(mid) = f.current_move {
                    let mv = get_move(mid);
                    if f.move_phase == MovePhase::Startup && mv.height == MoveHeight::Overhead {
                        // Crisp Overhead startup glint so defenders can visibly react!
                        let ox = x + f.facing * 18.0;
                        let oy = y - draw_h * 0.92;
                        draw_circle(ox, oy, 11.0, Color::new(1.0, 0.92, 0.45, 0.88));
                        draw_circle_lines(ox, oy, 11.0, 2.0, CRIMSON);
                    } else if f.move_phase == MovePhase::Active && mv.height == MoveHeight::Clinch {
                        // Unblockable Clinch/Guard-Peel break ring!
                        let cx = x + f.facing * 42.0;
                        let cy = y - draw_h * 0.62;
                        draw_circle_lines(cx, cy, 22.0, 4.0, GOLD);
                        draw_circle_lines(cx, cy, 14.0, 2.5, WHITE);
                    }
                }
            }
        }
    }

    fn draw_fighter(&self, f: &Fighter) {
        let vib_x = if self.hitstop > 0.0 && f.hit_vibrate > 0.5 {
            (get_time() as f32 * 95.0).sin() * f.hit_vibrate
        } else {
            0.0
        };
        let rx = f.x + vib_x;

        if f.state == FighterState::Attack
            && f.current_move == Some(MoveId::Dempsey)
            && matches!(f.move_phase, MovePhase::Startup | MovePhase::Active)
        {
            // Clean ground-anchored anime blue trailing afterimages (like the anime stills!)
            for i in (1..=2).rev() {
                let gx = rx - f.facing * (i as f32 * 22.0);
                self.draw_fighter_sprite(f, gx, f.y, Some(0.42 / i as f32));
            }
        } else if f.state == FighterState::Attack
            && f.current_move.map(|m| m.is_barrage()).unwrap_or(false)
            && f.move_phase == MovePhase::Active
        {
            for i in (1..=3).rev() {
                let off = (f.anim_time * 28.0 - i as f32 * 0.9).sin() * 32.0;
                self.draw_fighter_sprite(f, rx - f.facing * (i as f32 * 12.0) + off, f.y, Some(0.28 / i as f32));
            }
        } else if f.state == FighterState::Weave {
            let count = if f.weave_is_pivot { 3 } else { 2 };
            let step = if f.weave_is_pivot { 22.0 } else { 18.0 };
            for i in (1..=count).rev() {
                self.draw_fighter_sprite(f, rx - f.weave_dir * (i as f32 * step), f.y, Some(0.32 / i as f32));
            }
        }

        // Fighting Spirit & Signature Trait Aura!
        let trait_aura = f.engine_rev_timer > 0.0 || f.is_bloodlust() || f.armor_hits_left > 0;
        if f.state != FighterState::Down
            && (f.spirit >= 100.0 || f.hp / f.max_hp <= 0.25 || trait_aura)
        {
            let aura_col = if f.engine_rev_timer > 0.0 {
                Color::new(0.25, 0.85, 1.0, 1.0) // Ippo Jet-Engine Cyan Steam
            } else if f.is_bloodlust() {
                Color::new(0.98, 0.22, 0.08, 1.0) // Sendo Tiger Bloodlust Flame
            } else if f.armor_hits_left > 0 {
                GOLD // Takamura Champion Armor Gold
            } else if f.spirit >= 100.0 {
                f.config.accent
            } else {
                CRIMSON
            };
            for i in 0..7 {
                let phase = self.sim_time * 8.5 + i as f32 * 1.3;
                let rise = (phase.fract()) * 165.0;
                let ox = ((i as f32 - 3.0) * 16.0) + (phase * 2.0).sin() * 6.0;
                let a = (1.0 - rise / 165.0) * 0.68;
                draw_line(
                    rx + ox,
                    f.y - rise,
                    rx + ox,
                    f.y - rise - 26.0,
                    3.2,
                    Color::new(aura_col.r, aura_col.g, aura_col.b, a),
                );
            }
        }

        self.draw_fighter_sprite(f, rx, f.y, None);

        // Orbiting golden dizzy stars when caught by Grab Counter-Throw (3s stun until hit!)
        if f.state == FighterState::Hitstun && f.dizzy_stunned {
            let cy = f.y - 228.0;
            for i in 0..4 {
                let ang = self.sim_time * 6.5 + (i as f32) * (std::f32::consts::TAU * 0.25);
                let sx = rx + ang.cos() * 34.0;
                let sy = cy + ang.sin() * 10.0;
                draw_poly(sx, sy, 5, 7.5, self.sim_time * 120.0, GOLD);
                draw_poly_lines(sx, sy, 5, 7.5, self.sim_time * 120.0, 1.8, INK);
            }
            self.txt("STUNNED!", rx - 38.0, cy - 16.0, 16.0, GOLD);
        }

        // Bold manga sumi-ink punch brush smear on active punches!
        if f.state == FighterState::Attack && f.move_phase == MovePhase::Active {
            if let Some(mid) = f.current_move {
                let mv = get_move(mid);
                if matches!(mid, MoveId::FlickerJab | MoveId::ReaperBarrage) {
                    // Iconic Hitman-style multi-whip Flicker Jab arcs!
                    let sx = rx + f.facing * 24.0;
                    let sy = f.y - 122.0; // Launches from Mashiba's low Hitman left hand
                    let gx = rx + f.facing * (mv.range - 10.0);
                    let whip_count = if mid == MoveId::ReaperBarrage { 4 } else { 3 };
                    for w in 0..whip_count {
                        let phase = f.anim_time * 54.0 + w as f32 * 2.1;
                        let gy = f.y - 156.0 + phase.sin() * 20.0 + (w as f32 - 1.0) * 10.0;
                        let mx = sx + (gx - sx) * 0.52;
                        let my = sy + (gy - sy) * 0.42 + (phase * 1.4).cos() * 18.0;
                        let alpha = if w == 0 { 0.85 } else { 0.42 };
                        draw_line(sx, sy, mx, my, if w == 0 { 9.0 } else { 5.0 }, Color::new(0.06, 0.06, 0.08, alpha * 0.75));
                        draw_line(mx, my, gx, gy, if w == 0 { 6.5 } else { 3.5 }, Color::new(0.06, 0.06, 0.08, alpha * 0.75));
                        draw_line(sx, sy, mx, my, if w == 0 { 3.5 } else { 2.0 }, Color::new(0.66, 0.33, 0.97, alpha));
                        draw_line(mx, my, gx, gy, if w == 0 { 3.0 } else { 1.8 }, Color::new(0.95, 0.90, 1.0, alpha));
                        // Whip-tip purple glove snap ghost
                        draw_circle(gx, gy, if w == 0 { 9.0 } else { 6.0 }, Color::new(0.66, 0.33, 0.97, alpha * 0.75));
                        draw_circle_lines(gx, gy, if w == 0 { 9.0 } else { 6.0 }, 2.0, Color::new(0.06, 0.06, 0.08, alpha));
                    }
                } else {
                    let sx = rx + f.facing * 26.0;
                    let sy = f.y - if mv.is_body { 116.0 } else { 154.0 };
                    let gx = rx + f.facing * (mv.range - 12.0).max(58.0);
                    let is_upper = matches!(mid, MoveId::Gazelle | MoveId::Smash | MoveId::TigerSmash);
                    let gy = if is_upper { sy - 38.0 } else if mv.is_body { sy + 14.0 } else { sy - 6.0 };
                    let mx = (sx + gx) * 0.5;
                    let my = if is_upper { gy + 44.0 } else if mv.is_body { gy + 24.0 } else { (sy + gy) * 0.5 - 14.0 };
                    let outer_w = if mid.is_super() { 14.0 } else { 10.0 };
                    let inner_col = if mid == MoveId::Dempsey {
                        CRIMSON
                    } else if matches!(
                        mid,
                        MoveId::JoltCounter
                            | MoveId::ChoppingRight
                            | MoveId::Smash
                            | MoveId::RedLightning
                            | MoveId::TigerSmash
                    ) {
                        mv.accent
                    } else {
                        PAPER
                    };
                    // 2-segment curved manga ink brush arc
                    draw_line(sx, sy, mx, my, outer_w, Color::new(0.06, 0.06, 0.08, 0.65));
                    draw_line(mx, my, gx, gy, outer_w * 0.72, Color::new(0.06, 0.06, 0.08, 0.65));
                    draw_line(sx + f.facing * 8.0, sy, mx, my, 3.5, Color::new(inner_col.r, inner_col.g, inner_col.b, 0.9));
                    draw_line(mx, my, gx, gy, 3.0, Color::new(inner_col.r, inner_col.g, inner_col.b, 0.9));
                }
            }
        }
    }

    fn draw_hitbox_debug(&self, f: &Fighter) {
        if f.state == FighterState::Down {
            return;
        }
        const HURT_HALF_W: f32 = 34.0;
        let ext = hurtbox_extension(f);
        let h_h = 195.0 * f.config.height_scale;
        let h_y = f.y - h_h;
        let (hx0, hx1) = if f.facing > 0.0 {
            (f.x - HURT_HALF_W, f.x + HURT_HALF_W + ext)
        } else {
            (f.x - HURT_HALF_W - ext, f.x + HURT_HALF_W)
        };
        let hurt_col = if f.is_invulnerable() {
            Color::new(0.2, 0.75, 1.0, 0.22)
        } else {
            Color::new(0.13, 0.77, 0.37, 0.22)
        };
        draw_rectangle(hx0, h_y, hx1 - hx0, h_h, hurt_col);
        draw_rectangle_lines(hx0, h_y, hx1 - hx0, h_h, 2.0, Color::new(0.13, 0.77, 0.37, 0.85));

        if f.state == FighterState::Attack && f.move_phase == MovePhase::Active {
            if let Some(mid) = f.current_move {
                let mv = get_move(mid);
                // Visually exact: attacker.x + (mv.range - HURT_HALF_W) >= defender.x - HURT_HALF_W - ext
                // <=> (defender.x - attacker.x) <= mv.range + ext (exact try_apply_hit condition!)
                let reach = (mv.range - HURT_HALF_W).max(24.0);
                let (ax0, ax1) = if f.facing > 0.0 {
                    (f.x + 10.0, f.x + reach)
                } else {
                    (f.x - reach, f.x - 10.0)
                };
                let ay = if mv.is_body { f.y - 130.0 } else { f.y - 175.0 };
                let ah = 46.0;
                draw_rectangle(ax0, ay, ax1 - ax0, ah, Color::new(0.92, 0.18, 0.18, 0.28));
                draw_rectangle_lines(ax0, ay, ax1 - ax0, ah, 2.5, Color::new(0.92, 0.18, 0.18, 0.95));
            }
        }
    }

    fn draw_effects(&self) {
        // 1. Jagged 11-spike manga impact star bursts!
        for s in &self.impact_stars {
            let a = (s.life / s.max_life).clamp(0.0, 1.0);
            let spikes = 11usize;
            let outer_r = s.radius * (1.28 - a * 0.30);
            let inner_r = s.radius * 0.28;
            let fill_col = Color::new(PAPER.r, PAPER.g, PAPER.b, a);
            let stroke_col = Color::new(s.color.r, s.color.g, s.color.b, a);
            let center = vec2(s.x, s.y);
            let mut prev = vec2(0.0, 0.0);
            let mut first = vec2(0.0, 0.0);
            for i in 0..(spikes * 2) {
                let r = if i % 2 == 0 { outer_r } else { inner_r };
                let ang = s.rot + (i as f32 * std::f32::consts::PI) / spikes as f32;
                let pt = vec2(s.x + ang.cos() * r, s.y + ang.sin() * r);
                if i == 0 {
                    first = pt;
                } else {
                    draw_triangle(center, prev, pt, fill_col);
                    draw_line(prev.x, prev.y, pt.x, pt.y, 2.8, stroke_col);
                }
                prev = pt;
            }
            draw_triangle(center, prev, first, fill_col);
            draw_line(prev.x, prev.y, first.x, first.y, 2.8, stroke_col);
        }

        // 2. Velocity-aligned manga teardrop sweat & dust particles!
        for p in &self.particles {
            let a = (p.life / p.max_life).clamp(0.0, 1.0);
            let mut c = p.color;
            c.a = a;
            let spd = (p.vx * p.vx + p.vy * p.vy).sqrt();
            if spd > 40.0 {
                let ux = p.vx / spd;
                let uy = p.vy / spd;
                let px = -uy;
                let py = ux;
                let tip = vec2(p.x + ux * p.size * 2.2, p.y + uy * p.size * 2.2);
                let tail = vec2(p.x - ux * p.size * 1.5, p.y - uy * p.size * 1.5);
                let left = vec2(p.x + px * p.size * 0.9, p.y + py * p.size * 0.9);
                let right = vec2(p.x - px * p.size * 0.9, p.y - py * p.size * 0.9);
                let ink_a = Color::new(0.06, 0.06, 0.08, a);
                draw_triangle(tip, left, tail, c);
                draw_triangle(tip, tail, right, c);
                draw_line(tip.x, tip.y, left.x, left.y, 1.4, ink_a);
                draw_line(left.x, left.y, tail.x, tail.y, 1.4, ink_a);
                draw_line(tail.x, tail.y, right.x, right.y, 1.4, ink_a);
                draw_line(right.x, right.y, tip.x, tip.y, 1.4, ink_a);
            } else {
                draw_circle(p.x, p.y, p.size, c);
                draw_circle_lines(p.x, p.y, p.size, 1.2, Color::new(0.06, 0.06, 0.08, a));
            }
        }

        // 3. Hand-lettered Japanese Katakana + English Manga SFX Popups!
        for pop in &self.popups {
            let a = ((pop.life / pop.max_life) * 1.6).clamp(0.0, 1.0);
            let mut c = pop.color;
            c.a = a;
            let white_a = Color::new(1.0, 1.0, 1.0, a);
            let ink_a = Color::new(0.06, 0.06, 0.08, a);

            if let Some(font) = self.jp_font_big.as_ref().or(self.jp_font.as_ref()) {
                let jp_base: u16 = 34;
                let jp_scale = (30.0 * pop.scale) / jp_base as f32;
                let dims = measure_text(&pop.jp_text, Some(font), jp_base, jp_scale);
                let tx = pop.x - dims.width * 0.5;
                let ty = pop.y;
                // Thick white manga sticker halo + crisp ink outline
                for (ox, oy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (-2.0, -2.0), (2.0, 2.0), (-2.0, 2.0), (2.0, -2.0)] {
                    draw_text_ex(
                        &pop.jp_text,
                        tx + ox,
                        ty + oy,
                        TextParams { font: Some(font), font_size: jp_base, font_scale: jp_scale, color: white_a, ..Default::default() },
                    );
                }
                for (ox, oy) in [(-1.5, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
                    draw_text_ex(
                        &pop.jp_text,
                        tx + ox,
                        ty + oy,
                        TextParams { font: Some(font), font_size: jp_base, font_scale: jp_scale, color: ink_a, ..Default::default() },
                    );
                }
                draw_text_ex(
                    &pop.jp_text,
                    tx,
                    ty,
                    TextParams { font: Some(font), font_size: jp_base, font_scale: jp_scale, color: c, ..Default::default() },
                );

                // Crisp English sub-label directly below Katakana
                if !pop.sub_text.is_empty() {
                    let sub_sz = (15.0 * pop.scale.min(1.25)).round();
                    let sub_scale = (sub_sz * 0.88) / 22.0;
                    let sub_font = self.jp_font.as_ref().unwrap_or(font);
                    let sub_w = measure_text(&pop.sub_text, Some(sub_font), 22, sub_scale).width;
                    let sx = pop.x - sub_w * 0.5;
                    let sy = ty + 18.0 * pop.scale.min(1.2);
                    self.txt(&pop.sub_text, sx + 1.5, sy + 1.5, sub_sz, white_a);
                    self.txt(&pop.sub_text, sx - 1.0, sy - 1.0, sub_sz, white_a);
                    self.txt(&pop.sub_text, sx, sy, sub_sz, ink_a);
                }
            } else {
                let sz = 28.0 * pop.scale;
                self.txt(&pop.sub_text, pop.x - 52.0 + 2.0, pop.y + 2.0, sz, white_a);
                self.txt(&pop.sub_text, pop.x - 52.0, pop.y, sz, c);
            }
        }
    }

    fn draw_speed_lines(&self, alpha: f32) {
        let cx = VIRTUAL_W * 0.5;
        let cy = VIRTUAL_H * 0.5;
        for i in 0..40 {
            let angle = (i as f32 / 40.0) * std::f32::consts::TAU;
            let r0 = 260.0 + ((i * 37) % 100) as f32;
            let r1 = 740.0;
            draw_line(
                cx + angle.cos() * r0,
                cy + angle.sin() * r0,
                cx + angle.cos() * r1,
                cy + angle.sin() * r1,
                2.5,
                Color::new(0.06, 0.06, 0.08, alpha * 0.45),
            );
        }
    }

    fn draw_cut_in(&self, ci: &CutIn) {
        let progress = 1.0 - ci.timer / ci.max_timer;
        let slide = (progress * 9.0).min(1.0);
        let alpha = (ci.timer * 6.0).min(1.0) * 0.94;
        let is_left = ci.fighter.id == self.player.config.id;
        let ox = (1.0 - slide) * if is_left { -VIRTUAL_W } else { VIRTUAL_W };
        let y = 108.0;
        let h = 100.0;

        draw_rectangle(ox, y, VIRTUAL_W, h, Color::new(0.06, 0.06, 0.08, alpha));
        if let Some(port) = self.sprites.get_portrait(ci.fighter.id) {
            let pw = 180.0;
            let px = if is_left { ox + 28.0 } else { ox + VIRTUAL_W - pw - 28.0 };
            draw_texture_ex(
                port,
                px,
                y + 4.0,
                Color::new(1.0, 1.0, 1.0, alpha),
                DrawTextureParams { dest_size: Some(vec2(pw, h - 8.0)), ..Default::default() },
            );
        }
        let tx = if is_left { ox + 360.0 } else { ox + 120.0 };
        self.txt(ci.title, tx, y + 62.0, 44.0, ci.fighter.accent);
        draw_rectangle_lines(ox, y, VIRTUAL_W, h, 4.0, WHITE);
    }

    fn draw_hud(&self) {
        // Center round & clock (or Training Mode badge!)
        draw_rectangle(VIRTUAL_W * 0.5 - 66.0, 12.0, 132.0, 68.0, INK);
        draw_rectangle_lines(VIRTUAL_W * 0.5 - 66.0, 12.0, 132.0, 68.0, 3.0, PAPER);
        if self.training_mode {
            self.txt("TRAINING", VIRTUAL_W * 0.5 - 42.0, 32.0, 20.0, GOLD);
            self.txt("INF", VIRTUAL_W * 0.5 - 24.0, 64.0, 32.0, WHITE);
        } else {
            self.txt(&format!("ROUND {}/3", self.round), VIRTUAL_W * 0.5 - 42.0, 30.0, 18.0, GOLD);
            let secs = self.round_timer.ceil().max(0.0) as u32;
            self.txt(&format!("{}:{:02}", secs / 60, secs % 60), VIRTUAL_W * 0.5 - 32.0, 66.0, 38.0, WHITE);
        }

        if !self.training_mode && self.difficulty == Difficulty::Hard && !self.local_2p_mode && self.net_session.is_none() {
            draw_rectangle(VIRTUAL_W * 0.5 - 52.0, 84.0, 104.0, 20.0, CRIMSON);
            self.txt("HARD MODE", VIRTUAL_W * 0.5 - 40.0, 99.0, 16.0, WHITE);
        } else if self.local_2p_mode || self.net_session.is_some() {
            let y_off = if self.net_session.is_some() { 112.0 } else { 84.0 };
            draw_rectangle(VIRTUAL_W * 0.5 - 76.0, y_off, 152.0, 22.0, INK);
            draw_rectangle_lines(VIRTUAL_W * 0.5 - 76.0, y_off, 152.0, 22.0, 1.5, GOLD);
            self.txt(
                &format!("SET:  {}  -  {}", self.set_p1_wins, self.set_p2_wins),
                VIRTUAL_W * 0.5 - 52.0,
                y_off + 16.0,
                16.0,
                GOLD,
            );
        }

        self.draw_fighter_hud(20.0, 14.0, 366.0, &self.player, false);
        self.draw_fighter_hud(VIRTUAL_W - 20.0 - 366.0 - 72.0, 14.0, 366.0, &self.opponent, true);

        // Manga Combo Counter Badges!
        if self.player.combo_display >= 2 {
            let x = 28.0;
            let y = 114.0;
            draw_rectangle(x + 4.0, y + 4.0, 178.0, 44.0, INK);
            draw_rectangle(x, y, 178.0, 44.0, CRIMSON);
            draw_rectangle_lines(x, y, 178.0, 44.0, 3.0, GOLD);
            self.txt(&format!("{} HIT COMBO!", self.player.combo_display), x + 14.0, y + 30.0, 26.0, WHITE);
        }
        if self.opponent.combo_display >= 2 {
            let x = VIRTUAL_W - 206.0;
            let y = 114.0;
            draw_rectangle(x + 4.0, y + 4.0, 178.0, 44.0, INK);
            draw_rectangle(x, y, 178.0, 44.0, INK);
            draw_rectangle_lines(x, y, 178.0, 44.0, 3.0, Color::new(0.05, 0.65, 0.91, 1.0));
            self.txt(&format!("{} HIT COMBO!", self.opponent.combo_display), x + 14.0, y + 30.0, 26.0, GOLD);
        }
    }

    fn draw_fighter_hud(&self, x: f32, y: f32, bar_w: f32, f: &Fighter, align_right: bool) {
        let port_sz = 64.0;
        let port_x = if align_right { x + bar_w + 8.0 } else { x };
        let bar_x = if align_right { x } else { x + port_sz + 8.0 };

        draw_rectangle(port_x, y, port_sz, port_sz, PAPER);
        if let Some(p) = self.sprites.get_portrait(f.config.id) {
            draw_texture_ex(
                p,
                port_x,
                y,
                WHITE,
                DrawTextureParams { dest_size: Some(vec2(port_sz, port_sz)), ..Default::default() },
            );
        }
        draw_rectangle_lines(port_x, y, port_sz, port_sz, 3.0, PAPER);

        let name_x = if align_right { bar_x + bar_w - 170.0 } else { bar_x };
        self.txt(f.config.name, name_x, y + 16.0, 20.0, PAPER);

        // 3 KD dots
        for i in 0..3 {
            let dot_x = if align_right {
                bar_x + 10.0 + i as f32 * 18.0
            } else {
                bar_x + bar_w - 10.0 - i as f32 * 18.0
            };
            let col = if i < f.knockdowns { CRIMSON } else { Color::new(0.16, 0.16, 0.2, 1.0) };
            draw_circle(dot_x, y + 10.0, 6.0, col);
            draw_circle_lines(dot_x, y + 10.0, 6.0, 1.8, PAPER);
        }

        // HP bar + delayed yellow damage trail
        let hp_y = y + 22.0;
        let hp_h = 22.0;
        draw_rectangle(bar_x, hp_y, bar_w, hp_h, Color::new(0.10, 0.10, 0.13, 1.0));
        let hp_ratio = (f.hp / f.max_hp).clamp(0.0, 1.0);
        let trail_ratio = (f.hp_trail / f.max_hp).clamp(hp_ratio, 1.0);
        if trail_ratio > hp_ratio + 0.002 {
            let tw = bar_w * trail_ratio;
            let tx = if align_right { bar_x + (bar_w - tw) } else { bar_x };
            draw_rectangle(tx, hp_y, tw, hp_h, Color::new(0.99, 0.88, 0.28, 1.0));
        }
        let hw = bar_w * hp_ratio;
        let hx = if align_right { bar_x + (bar_w - hw) } else { bar_x };
        let hp_col = if hp_ratio < 0.28 { CRIMSON } else if align_right { Color::new(0.88, 0.90, 0.94, 1.0) } else { CRIMSON };
        draw_rectangle(hx, hp_y, hw, hp_h, hp_col);
        draw_rectangle_lines(bar_x, hp_y, bar_w, hp_h, 2.0, PAPER);

        // Stamina bar
        let st_y = hp_y + hp_h + 5.0;
        draw_rectangle(bar_x, st_y, bar_w, 9.0, Color::new(0.10, 0.10, 0.13, 1.0));
        let sw = bar_w * (f.stamina / f.max_stamina).clamp(0.0, 1.0);
        let sx = if align_right { bar_x + (bar_w - sw) } else { bar_x };
        draw_rectangle(sx, st_y, sw, 9.0, GOLD);

        // Spirit / Dempsey Roll gauge (player) + Signature Trait Badge (both sides)
        let (trait_lbl, trait_hot) = f.active_trait_badge();
        if !align_right {
            let sp_y = st_y + 14.0;
            let sp_w = bar_w * 0.62;
            draw_rectangle(bar_x, sp_y, sp_w, 13.0, Color::new(0.10, 0.10, 0.13, 1.0));
            let ready = f.spirit >= 100.0;
            let sp_col = if ready { Color::new(0.98, 0.80, 0.08, 1.0) } else { Color::new(0.13, 0.77, 0.37, 1.0) };
            draw_rectangle(bar_x, sp_y, sp_w * (f.spirit / 100.0).clamp(0.0, 1.0), 13.0, sp_col);
            draw_rectangle_lines(bar_x, sp_y, sp_w, 13.0, 2.0, if ready { GOLD } else { PAPER });
            let lbl = if ready {
                f.config.id.super_label().to_string()
            } else {
                format!("SPIRIT {}%", f.spirit as i32)
            };
            self.txt(&lbl, bar_x + sp_w + 8.0, sp_y + 12.0, 16.0, if ready { GOLD } else { PAPER });
            self.txt(
                trait_lbl,
                bar_x,
                sp_y + 29.0,
                14.0,
                if trait_hot { GOLD } else { Color::new(0.76, 0.78, 0.84, 0.9) },
            );
        } else {
            let tw = trait_lbl.len() as f32 * 8.2;
            self.txt(
                trait_lbl,
                bar_x + bar_w - tw,
                st_y + 26.0,
                14.0,
                if trait_hot { GOLD } else { Color::new(0.76, 0.78, 0.84, 0.9) },
            );
        }
    }

    fn draw_frame_meter(&self) {
        let w = 760.0;
        let h = 56.0;
        let x = (VIRTUAL_W - w) * 0.5;
        let y = if self.tutorial_mode || self.trial_mode {
            VIRTUAL_H - h - 122.0
        } else {
            VIRTUAL_H - h - 8.0
        };
        draw_rectangle(x, y, w, h, Color::new(0.06, 0.06, 0.08, 0.92));
        draw_rectangle_lines(x, y, w, h, 2.0, PAPER);

        if let Some(info) = &self.last_frame_info {
            let sign = if info.adv_f > 0 { "+" } else { "" };
            let adv_col = if info.adv_f > 0 { GREEN } else if info.adv_f < 0 { CRIMSON } else { WHITE };
            self.txt(&format!("{}  S:{}F A:{}F R:{}F", info.name, info.s, info.a, info.r), x + 12.0, y + 22.0, 18.0, PAPER);
            self.txt(&format!("ON {}: {}{}F", info.outcome, sign, info.adv_f), x + 12.0, y + 44.0, 18.0, adv_col);
        } else {
            self.txt("FRAME METER (60FPS) [F]", x + 12.0, y + 34.0, 18.0, GRAY);
        }

        let bar_x = x + 355.0;
        let tag_col = |t: FrameTickTag| match t {
            FrameTickTag::Idle => Color::new(0.16, 0.16, 0.20, 1.0),
            FrameTickTag::Startup => Color::new(0.22, 0.74, 0.97, 1.0),
            FrameTickTag::Active => CRIMSON,
            FrameTickTag::Recovery => Color::new(0.23, 0.51, 0.96, 1.0),
            FrameTickTag::Hitstun => GOLD,
            FrameTickTag::Blockstun => GRAY,
            FrameTickTag::Weave => GREEN,
        };
        for i in 0..48 {
            let pt = self.player.frame_history.get(i).copied().unwrap_or(FrameTickTag::Idle);
            let ot = self.opponent.frame_history.get(i).copied().unwrap_or(FrameTickTag::Idle);
            draw_rectangle(bar_x + i as f32 * 8.0, y + 10.0, 7.0, 14.0, tag_col(pt));
            draw_rectangle(bar_x + i as f32 * 8.0, y + 30.0, 7.0, 14.0, tag_col(ot));
        }
    }

    fn draw_down_overlay(&self) {
        if self.down.count > 0 {
            let txt = self.down.count.to_string();
            self.txt(&txt, VIRTUAL_W * 0.5 - 32.0, VIRTUAL_H * 0.5 - 20.0, 120.0, if self.down.count >= 8 { CRIMSON } else { PAPER });
        }
        if self.down.player_is_down && self.player.knockdowns < 3 {
            let bx = VIRTUAL_W * 0.5 - 160.0;
            let by = VIRTUAL_H * 0.5 + 48.0;
            draw_rectangle(bx - 16.0, by - 26.0, 352.0, 68.0, PAPER);
            draw_rectangle_lines(bx - 16.0, by - 26.0, 352.0, 68.0, 4.0, INK);
            self.txt("MASH BUTTONS TO GET UP!", bx + 38.0, by - 4.0, 22.0, INK);
            draw_rectangle(bx, by + 6.0, 320.0, 24.0, INK);
            draw_rectangle(bx, by + 6.0, 320.0 * (self.player.down_recover_progress / 100.0), 24.0, CRIMSON);
        }
    }

    fn draw_banner(&self) {
        let w = 520.0;
        let h = 76.0;
        let x = (VIRTUAL_W - w) * 0.5;
        let y = (VIRTUAL_H - h) * 0.5 - 20.0;
        draw_rectangle(x, y, w, h, INK);
        draw_rectangle_lines(x, y, w, h, 4.0, self.banner_color);
        self.txt(&self.banner_text, x + 56.0, y + 52.0, 46.0, WHITE);
    }

    fn draw_menu_button(&self, x: f32, y: f32, w: f32, h: f32, label: &str, selected: bool, primary: bool) {
        let bg = if selected {
            CRIMSON
        } else if primary {
            INK
        } else {
            WHITE
        };
        let fg = if selected || primary { WHITE } else { INK };
        draw_rectangle(x + 4.0, y + 4.0, w, h, INK);
        draw_rectangle(x, y, w, h, bg);
        draw_rectangle_lines(x, y, w, h, if selected { 4.0 } else { 3.0 }, if selected { GOLD } else { INK });
        self.txt(label, x + 18.0, y + h * 0.66, 24.0, fg);
    }

    fn draw_title_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.80));
        draw_rectangle(190.0, 28.0, 720.0, 544.0, PAPER);
        draw_rectangle_lines(190.0, 28.0, 720.0, 544.0, 5.0, INK);

        self.txt("EAST JAPAN ROOKIE KING - NATIVE EDITION", 340.0, 62.0, 22.0, CRIMSON);
        self.txt("HAJIME NO IPPO", 322.0, 112.0, 56.0, INK);

        let diff_lbl = format!("DIFFICULTY: {}", if self.difficulty == Difficulty::Hard { "HARD (WORLD STAGE)" } else { "NORMAL" });
        let items = [
            ("START TOURNAMENT", true),
            ("VERSUS (1P VS CPU)", false),
            ("LOCAL 2P VERSUS", false),
            ("ONLINE VERSUS (ROLLBACK NETCODE)", false),
            ("TUTORIAL (KAMOGAWA GYM)", false),
            ("COMBO TRIALS (ALL 6 BOXERS)", false),
            ("TRAINING MODE", false),
            ("WATCH REPLAYS", false),
            (diff_lbl.as_str(), false),
            ("SETTINGS (DISPLAY / KEYBINDS / CONTROLLER)", false),
            ("EXIT GAME", false),
        ];
        for (i, (lbl, prim)) in items.iter().enumerate() {
            self.draw_menu_button(280.0, 128.0 + i as f32 * 34.5, 540.0, 29.0, lbl, self.menu_idx == i, *prim);
        }

        let pad_msg = match (&self.input.pad_name, &self.input.p2_pad_name) {
            (Some(p1), Some(p2)) => format!("P1: {p1}  |  P2: {p2}"),
            (Some(p1), None) => format!("P1: {p1}  |  P2: Keyboard (Arrows + N/M/,/.)"),
            (None, _) => "Keyboard, Mouse, or Controller (D-Pad/Stick + A/Enter)".to_string(),
        };
        self.txt(&pad_msg, 225.0, 554.0, 17.0, Color::new(0.25, 0.25, 0.30, 1.0));
        self.txt(CURRENT_VERSION, 845.0, 554.0, 16.0, Color::new(0.35, 0.35, 0.40, 1.0));

        // GitHub Auto-Update Modal (if a newer release was detected on launch!)
        if !self.updater.dismissed {
            match self.updater.get_state() {
                UpdateState::Available(info) => {
                    draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.04, 0.04, 0.06, 0.72));
                    draw_rectangle(240.0, 174.0, 620.0, 260.0, PAPER);
                    draw_rectangle_lines(240.0, 174.0, 620.0, 260.0, 5.0, CRIMSON);
                    self.txt("NEW UPDATE AVAILABLE!", 360.0, 224.0, 36.0, CRIMSON);
                    self.txt(
                        &format!("Latest: {}   (Installed: {})", info.version, CURRENT_VERSION),
                        340.0,
                        266.0,
                        22.0,
                        INK,
                    );
                    let note: String = info.notes.chars().take(62).collect();
                    self.txt(&note, 274.0, 308.0, 18.0, Color::new(0.25, 0.25, 0.30, 1.0));
                    self.draw_menu_button(290.0, 354.0, 240.0, 48.0, "UPDATE NOW", self.update_btn_idx == 0, true);
                    self.draw_menu_button(570.0, 354.0, 240.0, 48.0, "LATER", self.update_btn_idx == 1, false);
                }
                UpdateState::Downloading => {
                    draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.04, 0.04, 0.06, 0.78));
                    draw_rectangle(250.0, 220.0, 600.0, 150.0, PAPER);
                    draw_rectangle_lines(250.0, 220.0, 600.0, 150.0, 5.0, GOLD);
                    self.txt("DOWNLOADING UPDATE...", 360.0, 282.0, 34.0, INK);
                    self.txt("The game will restart automatically when ready.", 310.0, 326.0, 20.0, CRIMSON);
                }
                UpdateState::Failed(msg) => {
                    draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.04, 0.04, 0.06, 0.72));
                    draw_rectangle(250.0, 210.0, 600.0, 170.0, PAPER);
                    draw_rectangle_lines(250.0, 210.0, 600.0, 170.0, 5.0, CRIMSON);
                    self.txt("UPDATE FAILED", 420.0, 260.0, 32.0, CRIMSON);
                    self.txt(&msg, 280.0, 304.0, 18.0, INK);
                    self.txt("Press Enter / Esc / Click to continue.", 370.0, 348.0, 17.0, GRAY);
                }
                _ => {}
            }
        }
    }

    fn draw_online_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.86));
        draw_rectangle(170.0, 56.0, 760.0, 488.0, PAPER);
        draw_rectangle_lines(170.0, 56.0, 760.0, 488.0, 5.0, INK);

        self.txt("ONLINE VERSUS  —  GGPO ROLLBACK NETCODE", 248.0, 102.0, 30.0, INK);
        self.txt("Direct P2P UDP (LAN / ZeroTier / Radmin / Port-Forward 7777)", 256.0, 130.0, 18.0, CRIMSON);

        let boxer_lbl = format!("YOUR BOXER:   <  {}  >", fighter_config_by_id(self.player_id, true).name);
        let delay_lbl = format!("INPUT DELAY:  <  {} FRAMES  >", self.online_delay);
        let is_hosting = self.net_session.as_ref().map(|s| s.is_host).unwrap_or(false);
        let is_joining = self.net_session.as_ref().map(|s| !s.is_host).unwrap_or(false);
        let host_lbl = if is_hosting {
            "CANCEL HOSTING".to_string()
        } else {
            format!("HOST MATCH  (UDP PORT {})", self.online_port)
        };
        let addr_lbl = if self.online_editing_addr {
            format!("JOIN IP:PORT:  {}_   [TYPE + ENTER]", self.online_join_addr)
        } else {
            format!("JOIN IP:PORT:  {}   [CLICK / ENTER TO EDIT]", self.online_join_addr)
        };
        let join_lbl = if is_joining { "CANCEL JOINING" } else { "JOIN MATCH" };
        let items = [
            (boxer_lbl.as_str(), false),
            (delay_lbl.as_str(), false),
            (host_lbl.as_str(), true),
            (addr_lbl.as_str(), false),
            (join_lbl, true),
            ("BACK TO MAIN MENU", false),
        ];
        for (i, (lbl, prim)) in items.iter().enumerate() {
            self.draw_menu_button(240.0, 152.0 + i as f32 * 52.0, 620.0, 42.0, lbl, self.menu_idx == i, *prim);
        }

        draw_rectangle(210.0, 474.0, 680.0, 48.0, INK);
        draw_rectangle_lines(210.0, 474.0, 680.0, 48.0, 2.0, GOLD);
        self.txt(&self.online_status, 224.0, 504.0, 19.0, GOLD);
    }

    fn draw_movelist_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.88));
        draw_rectangle(110.0, 44.0, 880.0, 512.0, PAPER);
        draw_rectangle_lines(110.0, 44.0, 880.0, 512.0, 5.0, INK);

        let fid = self.player.config.id;
        let cfg = self.player.config;
        let g_lbl = self.active_bind_short(ActionId::Guard);
        let l_lbl = self.active_bind_short(ActionId::Jab);
        let m_lbl = self.active_bind_short(ActionId::Liver);
        let h_lbl = self.active_bind_short(ActionId::Gazelle);
        let w_lbl = self.active_bind_short(ActionId::Weave);
        let s_lbl = self.active_bind_short(ActionId::Dempsey);
        let clinch_lbl = match self.input.pad_brand {
            ControllerBrand::PlayStation => format!("L1 / {l_lbl}+{m_lbl}"),
            ControllerBrand::Xbox => format!("LB / {l_lbl}+{m_lbl}"),
            ControllerBrand::None => format!("G / {l_lbl}+{m_lbl}"),
        };
        let dn = if self.input.pad_brand != ControllerBrand::None { "Down" } else { "S" };

        self.txt(&format!("MOVE LIST  —  {}", cfg.name), 146.0, 88.0, 32.0, INK);
        self.txt(
            &format!("HIGH GUARD: [{g_lbl}]  |  BODY GUARD: [{dn}]+[{g_lbl}]  |  ESC / ENTER TO CLOSE"),
            146.0,
            114.0,
            16.0,
            CRIMSON,
        );

        let moves: [(String, Option<ActionId>, bool, MoveId); 6] = [
            (l_lbl.clone(), Some(ActionId::Jab), false, fid.light_move()),
            (format!("{dn} + {l_lbl}"), Some(ActionId::Jab), true, fid.low_light_move()),
            (m_lbl.clone(), Some(ActionId::Liver), false, fid.med_move()),
            (h_lbl.clone(), Some(ActionId::Gazelle), false, fid.heavy_move()),
            (clinch_lbl.clone(), None, false, MoveId::Clinch),
            (format!("{s_lbl} (100% SP)"), Some(ActionId::Dempsey), false, fid.super_move()),
        ];

        self.txt("INPUT", 146.0, 148.0, 17.0, CRIMSON);
        self.txt("MOVE NAME", 350.0, 148.0, 17.0, CRIMSON);
        self.txt("HEIGHT", 575.0, 148.0, 17.0, CRIMSON);
        self.txt("STARTUP", 710.0, 148.0, 17.0, CRIMSON);
        self.txt("DMG", 820.0, 148.0, 17.0, CRIMSON);
        self.txt("RANGE", 890.0, 148.0, 17.0, CRIMSON);

        for (i, (inp_lbl, act_opt, _low, mid)) in moves.iter().enumerate() {
            let mv = get_move(*mid);
            let y = 160.0 + i as f32 * 40.0;
            draw_rectangle(138.0, y, 824.0, 34.0, if i % 2 == 0 { WHITE } else { Color::new(0.93, 0.90, 0.84, 1.0) });
            draw_rectangle_lines(138.0, y, 824.0, 34.0, 1.5, INK);
            match act_opt {
                Some(act) => self.draw_action_icon(*act, 144.0, y + 3.0, 28.0),
                None => {
                    if self.input.pad_brand != ControllerBrand::None {
                        self.draw_pad_icon("LeftTrigger", 144.0, y + 3.0, 28.0);
                    } else {
                        self.draw_key_icon("G", 144.0, y + 3.0, 28.0);
                    }
                }
            }
            self.txt(inp_lbl, 178.0, y + 23.0, 18.0, INK);
            self.txt(mv.name, 350.0, y + 23.0, 19.0, INK);
            let h_col = match mv.height {
                MoveHeight::Body => Color::new(0.85, 0.45, 0.0, 1.0),
                MoveHeight::Overhead => CRIMSON,
                MoveHeight::Clinch => GOLD,
                MoveHeight::Mid => DARKBLUE,
            };
            self.txt(mv.height.label(), 575.0, y + 23.0, 17.0, h_col);
            self.txt(&format!("{}F", mv.startup_f), 720.0, y + 23.0, 18.0, INK);
            self.txt(&format!("{}", mv.damage as i32), 826.0, y + 23.0, 18.0, INK);
            self.txt(&format!("{}px", mv.range as i32), 892.0, y + 23.0, 18.0, INK);
        }

        draw_rectangle(138.0, 410.0, 824.0, 132.0, INK);
        draw_rectangle_lines(138.0, 410.0, 824.0, 132.0, 2.5, GOLD);
        self.txt("MIXUP & COMBO GUIDE:", 156.0, 434.0, 19.0, GOLD);
        self.txt("- BODY beats HIGH GUARD. OVERHEAD beats BODY GUARD. CLINCH beats BOTH guards!", 156.0, 458.0, 16.5, WHITE);
        self.txt(
            &format!("- TARGET COMBO:  [{l_lbl}] -> [{m_lbl}] -> [{h_lbl}] -> [{s_lbl}]   |   FEINT: [{g_lbl}] during startup"),
            156.0,
            480.0,
            16.0,
            WHITE,
        );
        self.txt(
            &format!("- SPIRIT STEP (-25% SP):  Hit [{m_lbl}]/[{h_lbl}] -> [{w_lbl}] -> Extend Combo or Reset!"),
            156.0,
            502.0,
            16.0,
            Color::new(0.6, 0.95, 0.7, 1.0),
        );
        self.txt(
            &format!("- SUPER WEAVE (Side-Switch):  [{w_lbl}] -> [{w_lbl}]  |  Counter with GRAB ({clinch_lbl}) for 3s STUN!"),
            156.0,
            524.0,
            15.5,
            Color::new(0.45, 0.92, 1.0, 1.0),
        );
    }

    fn draw_input_history(&self) {
        let x = 14.0;
        let y = 172.0;
        draw_rectangle(x, y, 124.0, 250.0, Color::new(0.06, 0.06, 0.08, 0.76));
        draw_rectangle_lines(x, y, 124.0, 250.0, 1.5, PAPER);
        self.txt("INPUTS", x + 8.0, y + 18.0, 15.0, GOLD);
        for (i, (tok, frames)) in self.input_history.iter().rev().take(11).enumerate() {
            let ry = y + 38.0 + i as f32 * 19.0;
            let col = if i == 0 { WHITE } else { Color::new(0.80, 0.80, 0.84, 0.9) };
            self.txt(&format!("{:<8} {:>2}F", tok, frames.min(&99)), x + 8.0, ry, 14.0, col);
        }
    }

    fn draw_netcode_hud(&self, sess: &RollbackSession) {
        let txt = format!(
            "ONLINE ROLLBACK  |  PING: {}ms  |  DELAY: {}F  |  ROLLBACK: {}F  |  {}",
            sess.ping_ms,
            sess.input_delay,
            sess.last_rollback_frames,
            if sess.desync_detected { "DESYNC!" } else { "SYNC OK" }
        );
        let col = if sess.desync_detected { CRIMSON } else { GREEN };
        draw_rectangle(250.0, 86.0, 600.0, 22.0, Color::new(0.06, 0.06, 0.08, 0.88));
        draw_rectangle_lines(250.0, 86.0, 600.0, 22.0, 1.5, col);
        self.txt(&txt, 264.0, 102.0, 15.0, col);
    }

    fn draw_replays_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.84));
        draw_rectangle(140.0, 54.0, 820.0, 492.0, PAPER);
        draw_rectangle_lines(140.0, 54.0, 820.0, 492.0, 5.0, INK);
        self.txt("SAVED MATCH REPLAYS", 385.0, 98.0, 34.0, INK);

        if self.saved_replays.is_empty() {
            self.txt("No replays saved yet!", 425.0, 240.0, 26.0, CRIMSON);
            self.txt("Finish a bout and click SAVE REPLAY to record it.", 295.0, 280.0, 20.0, Color::new(0.3, 0.3, 0.35, 1.0));
        } else {
            let max_vis = 6usize;
            let start = self.menu_idx.saturating_sub(max_vis - 1).min(self.saved_replays.len().saturating_sub(max_vis));
            let end = (start + max_vis).min(self.saved_replays.len());
            for (slot, i) in (start..end).enumerate() {
                let r = &self.saved_replays[i].data;
                let secs = (r.total_frames as f32 / 60.0).round() as u32;
                let lbl = format!(
                    "vs {} [{}]  |  {}F ({}s)  |  {}",
                    r.opponent,
                    r.difficulty.to_uppercase(),
                    r.total_frames,
                    secs,
                    r.result
                );
                self.draw_menu_button(176.0, 126.0 + slot as f32 * 56.0, 748.0, 46.0, &lbl, self.menu_idx == i, false);
            }
        }

        let back_idx = self.saved_replays.len();
        self.draw_menu_button(430.0, 480.0, 240.0, 46.0, "BACK", self.menu_idx == back_idx, false);
    }

    fn draw_replay_hud(&self, rp: &ReplayPlayer) {
        let y = if self.show_frame_data { VIRTUAL_H - 96.0 } else { VIRTUAL_H - 36.0 };
        draw_rectangle(24.0, y, VIRTUAL_W - 48.0, 28.0, Color::new(0.06, 0.06, 0.08, 0.90));
        draw_rectangle_lines(24.0, y, VIRTUAL_W - 48.0, 28.0, 2.0, GOLD);
        let status = if rp.paused { "PAUSED" } else { "REPLAY" };
        let p_in = if rp.last_p_str.is_empty() { "-" } else { &rp.last_p_str };
        let o_in = if rp.last_o_str.is_empty() { "-" } else { &rp.last_o_str };
        let txt = format!(
            "{}  |  F: {}/{}  |  {:.2}x  |  P1: {}  CPU: {}  |  [A/SPC] Pause  [L/R] Speed  [R] Restart  [F] Frames  [B/ESC] Exit",
            status, rp.frame, rp.data.total_frames, rp.speed(), p_in, o_in
        );
        self.txt(&txt, 36.0, y + 19.0, 16.0, GOLD);
    }

    fn draw_select_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.84));
        draw_rectangle(48.0, 62.0, 1004.0, 474.0, PAPER);
        draw_rectangle_lines(48.0, 62.0, 1004.0, 474.0, 5.0, INK);

        let header = if self.select_step == 0 {
            if self.tournament_mode {
                "TOURNAMENT  —  SELECT YOUR BOXER"
            } else if self.training_mode {
                "TRAINING  —  SELECT YOUR BOXER"
            } else {
                "VERSUS  —  SELECT YOUR BOXER"
            }
        } else {
            let p_name = fighter_config_by_id(self.player_id, true).short_name;
            let role = if self.training_mode { "DUMMY" } else { "OPPONENT" };
            return self.draw_select_cards_with_header(&format!("SELECT {role}  (YOU: {p_name})"));
        };
        self.draw_select_cards_with_header(header);
    }

    fn draw_select_cards_with_header(&self, header: &str) {
        self.txt(header, 86.0, 96.0, 28.0, INK);
        // Clickable / [T] Stage Selector pill!
        self.draw_menu_button(
            760.0,
            68.0,
            264.0,
            36.0,
            &format!("[T] {}", self.stage.label()),
            false,
            true,
        );

        for (i, &fid) in ALL_FIGHTER_IDS.iter().enumerate() {
            let cfg = fighter_config_by_id(fid, self.select_step == 0);
            let col = i % 3;
            let row = i / 3;
            let cx = 86.0 + col as f32 * 316.0;
            let cy = 122.0 + row as f32 * 172.0;
            let sel = self.menu_idx == i;
            let is_picked_p1 = self.select_step == 1 && fid == self.player_id;
            draw_rectangle(cx, cy, 296.0, 158.0, if sel { Color::new(1.0, 0.96, 0.88, 1.0) } else { WHITE });
            draw_rectangle_lines(cx, cy, 296.0, 158.0, if sel { 5.0 } else { 3.0 }, if sel { CRIMSON } else { INK });
            if let Some(p) = self.sprites.get_portrait(fid) {
                draw_texture_ex(p, cx + 8.0, cy + 8.0, WHITE, DrawTextureParams { dest_size: Some(vec2(114.0, 142.0)), ..Default::default() });
            }
            if is_picked_p1 {
                draw_rectangle(cx + 8.0, cy + 8.0, 46.0, 20.0, CRIMSON);
                self.txt("P1", cx + 18.0, cy + 23.0, 16.0, WHITE);
            }
            self.txt(cfg.short_name, cx + 130.0, cy + 32.0, 24.0, INK);
            self.txt(cfg.style, cx + 130.0, cy + 54.0, 14.0, Color::new(0.3, 0.3, 0.35, 1.0));
            self.draw_action_icon(ActionId::Liver, cx + 128.0, cy + 63.0, 20.0);
            self.txt(get_move(fid.med_move()).name, cx + 152.0, cy + 79.0, 13.5, DARKBLUE);
            self.draw_action_icon(ActionId::Gazelle, cx + 128.0, cy + 84.0, 20.0);
            self.txt(get_move(fid.heavy_move()).name, cx + 152.0, cy + 100.0, 13.5, CRIMSON);
            self.draw_action_icon(ActionId::Dempsey, cx + 128.0, cy + 105.0, 20.0);
            self.txt(get_move(fid.super_move()).name, cx + 152.0, cy + 121.0, 13.5, cfg.accent);
            self.txt(&format!("HP:{} SPD:{}", cfg.max_hp as i32, cfg.speed as i32), cx + 130.0, cy + 144.0, 15.0, INK);
        }

        if self.menu_idx < ALL_FIGHTER_IDS.len() {
            let sel_cfg = fighter_config_by_id(ALL_FIGHTER_IDS[self.menu_idx], self.select_step == 0);
            draw_rectangle(86.0, 456.0, 928.0, 32.0, Color::new(0.08, 0.08, 0.11, 0.94));
            draw_rectangle_lines(86.0, 456.0, 928.0, 32.0, 2.0, sel_cfg.accent);
            let banner = format!("TRAIT [{}]: {}", sel_cfg.trait_name, sel_cfg.trait_desc);
            self.txt(&banner, 102.0, 478.0, 16.0, GOLD);
        }

        let back_lbl = if self.select_step == 1 { "BACK TO BOXER" } else { "BACK" };
        self.draw_menu_button(430.0, 496.0, 240.0, 42.0, back_lbl, self.menu_idx == 6, false);
    }

    fn draw_intro_overlay(&self) {
        let p_cfg = self.player.config;
        let opp = self.opponent.config;
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.84));
        draw_rectangle(150.0, 74.0, 800.0, 452.0, PAPER);
        draw_rectangle_lines(150.0, 74.0, 800.0, 452.0, 5.0, INK);

        let diff_str = if self.difficulty == Difficulty::Hard { " - HARD MODE" } else { "" };
        let title_hdr = if self.tournament_mode {
            format!("TOURNAMENT BOUT {} OF {}{}", self.bout_index + 1, self.tournament_roster.len(), diff_str)
        } else {
            format!("EXHIBITION MATCH{}", diff_str)
        };
        self.txt(&title_hdr, 360.0, 118.0, 26.0, CRIMSON);

        // Portraits side by side
        if let Some(p) = self.sprites.get_portrait(p_cfg.id) {
            draw_texture_ex(p, 190.0, 145.0, WHITE, DrawTextureParams { dest_size: Some(vec2(290.0, 165.0)), ..Default::default() });
            draw_rectangle_lines(190.0, 145.0, 290.0, 165.0, 4.0, INK);
        }
        self.txt(p_cfg.name, 200.0, 340.0, 24.0, INK);

        self.txt("VS", 522.0, 240.0, 48.0, CRIMSON);

        if let Some(p) = self.sprites.get_portrait(opp.id) {
            draw_texture_ex(p, 620.0, 145.0, WHITE, DrawTextureParams { dest_size: Some(vec2(290.0, 165.0)), ..Default::default() });
            draw_rectangle_lines(620.0, 145.0, 290.0, 165.0, 4.0, INK);
        }
        self.txt(opp.name, 630.0, 340.0, 24.0, INK);
        self.txt(opp.quote, 190.0, 398.0, 19.0, Color::new(0.2, 0.2, 0.25, 1.0));

        self.draw_menu_button(370.0, 440.0, 360.0, 54.0, "STEP INTO THE RING [A / ENTER]", true, true);
    }

    fn draw_trials_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.86));
        draw_rectangle(56.0, 28.0, 988.0, 540.0, PAPER);
        draw_rectangle_lines(56.0, 28.0, 988.0, 540.0, 5.0, INK);

        let cleared_count: usize = self
            .trial_cleared
            .iter()
            .flat_map(|r| r.iter())
            .filter(|&&c| c)
            .count();
        self.txt("COMBO TRIALS  —  SELECT A BOXER & ROUTE", 84.0, 74.0, 32.0, INK);
        self.txt(
            &format!("CLEARED: {} / 12", cleared_count),
            830.0,
            74.0,
            24.0,
            if cleared_count == 12 { GREEN } else { CRIMSON },
        );
        self.txt("TRIAL 1: Practical Confirm / Style Route", 252.0, 102.0, 16.0, DARKBLUE);
        self.txt("TRIAL 2: True Max-Damage Optimal Punish", 644.0, 102.0, 16.0, CRIMSON);

        for (row, &fid) in ALL_FIGHTER_IDS.iter().enumerate() {
            let cfg = fighter_config_by_id(fid, true);
            let ry = 112.0 + row as f32 * 64.0;

            // Boxer portrait & name badge on left
            draw_rectangle(78.0, ry, 162.0, 56.0, Color::new(0.10, 0.10, 0.13, 1.0));
            draw_rectangle_lines(78.0, ry, 162.0, 56.0, 2.0, cfg.accent);
            if let Some(p) = self.sprites.get_portrait(fid) {
                draw_texture_ex(
                    p,
                    82.0,
                    ry + 4.0,
                    WHITE,
                    DrawTextureParams { dest_size: Some(vec2(46.0, 48.0)), ..Default::default() },
                );
            }
            self.txt(cfg.short_name, 136.0, ry + 28.0, 18.0, WHITE);
            let row_clears = self.trial_cleared[row].iter().filter(|&&c| c).count();
            self.txt(
                &format!("{}/2 CLEAR", row_clears),
                136.0,
                ry + 47.0,
                13.0,
                if row_clears == 2 { GREEN } else { GOLD },
            );

            // 2 Trial cards for this boxer
            for col in 0..2usize {
                let idx = row * 2 + col;
                let rx = 250.0 + col as f32 * 392.0;
                let sel = self.menu_idx == idx;
                let done = self.trial_cleared[row][col];
                let (title, _hint, steps) = Self::trial_spec(fid, col);
                let dyn_hint = self.trial_hint_dynamic(steps);

                let bg = if sel {
                    Color::new(1.0, 0.95, 0.84, 1.0)
                } else if done {
                    Color::new(0.88, 0.98, 0.90, 1.0)
                } else {
                    WHITE
                };
                let border = if sel {
                    CRIMSON
                } else if done {
                    GREEN
                } else {
                    INK
                };
                draw_rectangle(rx, ry, 376.0, 56.0, bg);
                draw_rectangle_lines(rx, ry, 376.0, 56.0, if sel { 4.0 } else { 2.0 }, border);
                self.txt(title, rx + 10.0, ry + 23.0, 16.0, INK);
                self.txt(
                    &dyn_hint,
                    rx + 10.0,
                    ry + 44.0,
                    12.5,
                    Color::new(0.28, 0.28, 0.34, 1.0),
                );
                if done {
                    draw_rectangle(rx + 312.0, ry + 6.0, 56.0, 20.0, GREEN);
                    self.txt("CLEAR", rx + 318.0, ry + 21.0, 13.0, WHITE);
                }
            }
        }

        self.draw_menu_button(430.0, 504.0, 240.0, 42.0, "BACK [ESC]", self.menu_idx == 12, false);
    }

    fn draw_trial_hud(&self) {
        let fid = ALL_FIGHTER_IDS[self.trial_char_idx];
        let (title, _hint, steps) = Self::trial_spec(fid, self.trial_variant_idx);
        let cleared = self.trial_clear_timer > 0.0;
        let cleared_count: usize = self
            .trial_cleared
            .iter()
            .flat_map(|r| r.iter())
            .filter(|&&c| c)
            .count();

        let box_y = VIRTUAL_H - 114.0;
        let demo_cyan = Color::new(0.25, 0.85, 1.0, 1.0);
        let border_col = if self.trial_demo_active {
            demo_cyan
        } else if cleared {
            GREEN
        } else {
            GOLD
        };
        draw_rectangle(24.0, box_y, VIRTUAL_W - 48.0, 104.0, Color::new(0.06, 0.06, 0.09, 0.93));
        draw_rectangle_lines(24.0, box_y, VIRTUAL_W - 48.0, 104.0, 3.0, border_col);

        let hdr = if self.trial_demo_active {
            format!("DEMO PLAYING  —  {}  {}", self.player.config.short_name, title)
        } else {
            format!("{}  —  {}", self.player.config.short_name, title)
        };
        self.txt(&hdr, 40.0, box_y + 24.0, 19.0, border_col);

        // Clickable [E] WATCH EXAMPLE / STOP DEMO button!
        let btn_x = VIRTUAL_W - 392.0;
        let btn_y = box_y + 4.0;
        let btn_bg = if self.trial_demo_active { CRIMSON } else { Color::new(0.10, 0.34, 0.52, 1.0) };
        draw_rectangle(btn_x, btn_y, 174.0, 26.0, btn_bg);
        draw_rectangle_lines(btn_x, btn_y, 174.0, 26.0, 1.5, WHITE);
        let btn_lbl = if self.trial_demo_active { "[E] STOP DEMO" } else { "[E] WATCH EXAMPLE" };
        self.txt(btn_lbl, btn_x + 12.0, btn_y + 18.0, 14.5, WHITE);

        let status = if cleared {
            "TRIAL CLEAR!!".to_string()
        } else {
            format!("CLEARED: {}/12", cleared_count)
        };
        self.txt(&status, VIRTUAL_W - 204.0, box_y + 24.0, 19.0, if cleared { GREEN } else { WHITE });

        // Live step-by-step combo checklist pills!
        let n = steps.len().max(1);
        let total_w = VIRTUAL_W - 80.0;
        let gap = if n >= 8 { 10.0 } else { 14.0 };
        let pill_w = ((total_w - gap * (n - 1) as f32) / n as f32).min(138.0);
        let pill_y = box_y + 36.0;
        let pill_h = 34.0;
        let font_sz = if n >= 8 { 12.5 } else { 14.5 };
        for (i, st) in steps.iter().enumerate() {
            let px = 40.0 + i as f32 * (pill_w + gap);
            let done = i < self.trial_step_idx || cleared;
            let active = !cleared && i == self.trial_step_idx;
            let bg = if done {
                Color::new(0.10, 0.45, 0.22, 0.95)
            } else if active {
                Color::new(0.28, 0.20, 0.06, 0.95)
            } else {
                Color::new(0.13, 0.14, 0.18, 0.95)
            };
            let border = if done {
                GREEN
            } else if active {
                GOLD
            } else {
                Color::new(0.35, 0.36, 0.42, 1.0)
            };
            draw_rectangle(px, pill_y, pill_w, pill_h, bg);
            draw_rectangle_lines(px, pill_y, pill_w, pill_h, if active { 2.5 } else { 1.5 }, border);
            let icon_sz = 24.0;
            self.draw_trial_step_icon(*st, px + 5.0, pill_y + 5.0, icon_sz);
            let lbl = self.trial_step_bind_label(*st);
            self.txt(&lbl, px + 33.0, pill_y + 22.0, font_sz, if done || active { WHITE } else { PAPER });
            if i + 1 < n {
                self.txt(">", px + pill_w + 2.0, pill_y + 23.0, 14.0, GOLD);
            }
        }

        let dyn_hint = self.trial_hint_dynamic(steps);
        self.txt(
            &format!("INPUTS: {}  |  [R] Reset  [TAB] Next  [BACKSPACE] Trial List  [ESC] Pause", dyn_hint),
            40.0,
            box_y + 92.0,
            14.5,
            Color::new(0.75, 0.90, 1.0, 1.0),
        );
    }

    fn draw_tutorial_hud(&self) {
        if self.tutorial_step >= 12 {
            draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.78));
            draw_rectangle(200.0, 145.0, 700.0, 290.0, PAPER);
            draw_rectangle_lines(200.0, 145.0, 700.0, 290.0, 5.0, GOLD);
            self.txt("KAMOGAWA GYM GRADUATE!!", 285.0, 210.0, 40.0, CRIMSON);
            self.txt("You completed all 12 boxing fundamentals & advanced techniques:", 245.0, 258.0, 20.0, INK);
            self.txt("Mixups, Weave Slip, Combos, Feints, Spirit Step, Rope Bounce, Super Weave & Weave Catch!", 212.0, 290.0, 15.0, DARKBLUE);
            self.draw_menu_button(350.0, 344.0, 400.0, 52.0, "RETURN TO MAIN MENU [ENTER / CLICK]", true, true);
            return;
        }

        let (title, desc, _controls, goal) = Self::tutorial_spec(self.tutorial_step);
        let controls = self.tutorial_controls_hint(self.tutorial_step);
        let cleared = self.tutorial_clear_timer > 0.0;
        let box_y = VIRTUAL_H - 104.0;
        draw_rectangle(24.0, box_y, VIRTUAL_W - 48.0, 94.0, Color::new(0.06, 0.06, 0.09, 0.92));
        draw_rectangle_lines(24.0, box_y, VIRTUAL_W - 48.0, 94.0, 3.0, if cleared { GREEN } else { GOLD });

        self.txt(title, 42.0, box_y + 26.0, 22.0, if cleared { GREEN } else { GOLD });
        let prog_txt = if cleared {
            "CLEAR!!".to_string()
        } else {
            format!("PROGRESS: {} / {}", self.tutorial_progress, goal)
        };
        self.txt(&prog_txt, VIRTUAL_W - 220.0, box_y + 26.0, 21.0, if cleared { GREEN } else { WHITE });
        self.txt(desc, 42.0, box_y + 54.0, 17.0, PAPER);
        self.txt(
            &format!("{}   |   [R] Reset   [TAB] Skip   [ESC] Pause", controls),
            42.0,
            box_y + 80.0,
            15.0,
            Color::new(0.75, 0.90, 1.0, 1.0),
        );
        if let Some(act) = Self::tutorial_primary_action(self.tutorial_step) {
            self.draw_action_icon(act, VIRTUAL_W - 78.0, box_y + 46.0, 38.0);
        } else if self.tutorial_step == 3 || self.tutorial_step == 11 {
            if self.input.pad_brand != ControllerBrand::None {
                self.draw_pad_icon("LeftTrigger", VIRTUAL_W - 78.0, box_y + 46.0, 38.0);
            } else {
                self.draw_key_icon("G", VIRTUAL_W - 78.0, box_y + 46.0, 38.0);
            }
        }
    }

    fn draw_combo_stats_box(&self) {
        let bx = VIRTUAL_W - 236.0;
        let by = 114.0;
        let bw = 222.0;
        let bh = 88.0;
        draw_rectangle(bx, by, bw, bh, Color::new(0.06, 0.06, 0.09, 0.86));
        draw_rectangle_lines(bx, by, bw, bh, 2.0, GOLD);
        self.txt(
            &format!("COMBO DMG:  {}", self.training_combo_dmg),
            bx + 12.0,
            by + 24.0,
            18.0,
            GOLD,
        );
        self.txt(
            &format!("HITS: {}   |   LAST: {}", self.training_combo_hits, self.training_last_hit_dmg),
            bx + 12.0,
            by + 48.0,
            15.5,
            PAPER,
        );
        let sc_col = if self.training_last_scale_pct >= 80 {
            GREEN
        } else if self.training_last_scale_pct >= 50 {
            GOLD
        } else {
            CRIMSON
        };
        self.txt(
            &format!("LAST HIT SCALING: {}%", self.training_last_scale_pct),
            bx + 12.0,
            by + 74.0,
            15.5,
            sc_col,
        );
    }

    fn draw_training_hud(&self) {
        let y = if self.show_frame_data { VIRTUAL_H - 96.0 } else { VIRTUAL_H - 36.0 };
        draw_rectangle(24.0, y, VIRTUAL_W - 48.0, 28.0, Color::new(0.06, 0.06, 0.08, 0.90));
        let border_col = if self.dummy_recording { CRIMSON } else if self.dummy_playing { GREEN } else { GOLD };
        draw_rectangle_lines(24.0, y, VIRTUAL_W - 48.0, 28.0, 2.0, border_col);
        let sp = if self.training_auto_spirit { "100%" } else { "NORM" };
        let rec = if self.dummy_recording {
            "REC●"
        } else if self.dummy_playing {
            "LOOP▶"
        } else {
            "IDLE"
        };
        let txt = format!(
            "[1] {} | [2] SP:{} | [3] REC [4] PLAY ({}) | [R] RST | [M] MOVES | COMBO: {}H ({}D)",
            self.dummy_mode.label(),
            sp,
            rec,
            self.training_combo_hits,
            self.training_combo_dmg
        );
        self.txt(&txt, 34.0, y + 19.0, 15.0, border_col);
    }

    fn draw_pause_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.78));
        if self.training_mode {
            draw_rectangle(310.0, 96.0, 480.0, 408.0, PAPER);
            draw_rectangle_lines(310.0, 96.0, 480.0, 408.0, 5.0, INK);
            self.txt("TRAINING PAUSED", 408.0, 144.0, 36.0, INK);

            let dummy_lbl = format!("DUMMY: {}", self.dummy_mode.label());
            let spirit_lbl = format!("SPIRIT: {}", if self.training_auto_spirit { "AUTO 100%" } else { "NORMAL" });
            let items = [
                "RESUME",
                "MOVE LIST & COMBOS",
                dummy_lbl.as_str(),
                spirit_lbl.as_str(),
                "RESET POSITIONS",
                "SETTINGS",
                "MAIN MENU",
            ];
            for (i, lbl) in items.iter().enumerate() {
                self.draw_menu_button(365.0, 166.0 + i as f32 * 44.0, 370.0, 36.0, lbl, self.menu_idx == i, i == 0);
            }
        } else {
            draw_rectangle(330.0, 108.0, 440.0, 382.0, PAPER);
            draw_rectangle_lines(330.0, 108.0, 440.0, 382.0, 5.0, INK);
            self.txt("PAUSED", 482.0, 158.0, 44.0, INK);

            let items = ["RESUME", "MOVE LIST & COMBOS", "RESTART BOUT", "SETTINGS", "MAIN MENU"];
            for (i, lbl) in items.iter().enumerate() {
                self.draw_menu_button(365.0, 184.0 + i as f32 * 54.0, 370.0, 44.0, lbl, self.menu_idx == i, i == 0);
            }
        }
    }

    fn draw_settings_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.86));
        draw_rectangle(140.0, 34.0, 820.0, 532.0, PAPER);
        draw_rectangle_lines(140.0, 34.0, 820.0, 532.0, 5.0, INK);

        self.txt("SETTINGS  (ARROWS/STICK + ENTER/A, ESC/B BACK)", 168.0, 68.0, 24.0, INK);
        let pad_lbl = match &self.input.pad_name {
            Some(n) => format!("Controller: {n}"),
            None => "Controller: None detected".to_string(),
        };
        self.txt(&pad_lbl, 168.0, 92.0, 17.0, if self.input.pad_name.is_some() { DARKGREEN } else { GRAY });

        // Row 0: Display Mode
        let disp = if self.input.settings.fullscreen { "FULLSCREEN (F11)" } else { "WINDOWED (F11)" };
        self.draw_menu_button(168.0, 104.0, 764.0, 34.0, &format!("DISPLAY MODE:   {disp}"), self.settings_row == 0, false);

        // Row 1: Audio SFX | BGM Music
        let sfx = if self.audio.muted { "OFF" } else { "ON" };
        let bgm = if self.audio.bgm_muted { "OFF" } else { "ON" };
        self.draw_menu_button(168.0, 144.0, 376.0, 34.0, &format!("SFX: {sfx}"), self.settings_row == 1 && self.settings_col == 0, false);
        self.draw_menu_button(556.0, 144.0, 376.0, 34.0, &format!("BGM MUSIC: {bgm}"), self.settings_row == 1 && self.settings_col == 1, false);

        // Rows 2..=10: Key & Controller Bindings
        self.txt("ACTION", 176.0, 200.0, 17.0, CRIMSON);
        self.txt("KEYBOARD", 470.0, 200.0, 17.0, CRIMSON);
        self.txt("CONTROLLER", 690.0, 200.0, 17.0, CRIMSON);

        for (i, (act, name)) in ALL_ACTIONS.iter().enumerate() {
            let row = i + 2;
            let ry = 208.0 + i as f32 * 33.0;
            let idx = action_index(*act);
            let k_sel = self.settings_row == row && self.settings_col == 0;
            let p_sel = self.settings_row == row && self.settings_col == 1;
            let k_listen = self.listening_rebind == Some((idx, 0));
            let p_listen = self.listening_rebind == Some((idx, 1));

            self.txt(name, 176.0, ry + 22.0, 19.0, INK);

            let k_txt = if k_listen { "PRESS KEY..." } else { &self.input.settings.keys[idx] };
            draw_rectangle(460.0, ry + 2.0, 200.0, 27.0, if k_listen { CRIMSON } else if k_sel { GOLD } else { WHITE });
            draw_rectangle_lines(460.0, ry + 2.0, 200.0, 27.0, 2.0, INK);
            if !k_listen {
                self.draw_key_icon(&self.input.settings.keys[idx], 466.0, ry + 3.0, 24.0);
            }
            self.txt(k_txt, if k_listen { 472.0 } else { 498.0 }, ry + 21.0, 18.0, if k_listen { WHITE } else { INK });

            let brand = if self.input.pad_brand == ControllerBrand::None {
                ControllerBrand::Xbox
            } else {
                self.input.pad_brand
            };
            let p_code = &self.input.settings.pad[idx];
            let p_txt = if p_listen { "PRESS BTN..." } else { pad_to_label_for(p_code, brand) };
            draw_rectangle(680.0, ry + 2.0, 240.0, 27.0, if p_listen { CRIMSON } else if p_sel { GOLD } else { WHITE });
            draw_rectangle_lines(680.0, ry + 2.0, 240.0, 27.0, 2.0, INK);
            if !p_listen {
                let is_ps = brand == ControllerBrand::PlayStation;
                if let Some(ik) = pad_to_icon_key(p_code) {
                    if let Some(tex) = self.sprites.get_prompt(is_ps, ik) {
                        draw_texture_ex(
                            tex,
                            686.0,
                            ry + 3.0,
                            WHITE,
                            DrawTextureParams { dest_size: Some(vec2(24.0, 24.0)), ..Default::default() },
                        );
                    }
                }
            }
            self.txt(p_txt, if p_listen { 692.0 } else { 718.0 }, ry + 21.0, 18.0, if p_listen { WHITE } else { INK });
        }

        // Row 11: Reset Defaults | Done
        self.draw_menu_button(168.0, 514.0, 340.0, 38.0, "RESET DEFAULTS", self.settings_row == 11 && self.settings_col == 0, false);
        self.draw_menu_button(592.0, 514.0, 340.0, 38.0, "DONE", self.settings_row == 11 && self.settings_col == 1, true);
    }

    fn draw_result_overlay(&self) {
        draw_rectangle(0.0, 0.0, VIRTUAL_W, VIRTUAL_H, Color::new(0.06, 0.06, 0.08, 0.84));
        draw_rectangle(170.0, 96.0, 760.0, 410.0, PAPER);
        draw_rectangle_lines(170.0, 96.0, 760.0, 410.0, 5.0, INK);

        // Manga Bout Performance Rank stamp (S / A / B / C)!
        let score: i32 = if self.last_player_won { 60 } else { 15 }
            + (self.player.stats.counters as i32 * 8)
            + (self.player.stats.weaves as i32 * 5)
            + (self.player.stats.max_combo as i32 * 6)
            - (self.player.knockdowns as i32 * 18);
        let (rank_lbl, rank_col) = if self.last_player_won && score >= 95 && self.player.knockdowns == 0 {
            ("S", GOLD)
        } else if self.last_player_won && score >= 75 {
            ("A", CRIMSON)
        } else if score >= 45 {
            ("B", DARKBLUE)
        } else {
            ("C", GRAY)
        };
        draw_rectangle(842.0, 112.0, 68.0, 72.0, INK);
        draw_rectangle_lines(842.0, 112.0, 68.0, 72.0, 3.0, rank_col);
        self.txt("RANK", 854.0, 130.0, 14.0, PAPER);
        self.txt(rank_lbl, 862.0, 174.0, 46.0, rank_col);

        let is_champ = self.last_player_won
            && self.tournament_mode
            && self.bout_index + 1 >= self.tournament_roster.len();
        let title = if is_champ {
            "TOURNAMENT CHAMPION!".to_string()
        } else if self.net_session.is_some() || self.local_2p_mode {
            let win_name = if self.last_player_won {
                self.player.config.short_name
            } else {
                self.opponent.config.short_name
            };
            format!("WINNER: {win_name}!")
        } else if self.last_player_won {
            format!("WINNER: {}!", self.player.config.short_name)
        } else {
            "DEFEAT".to_string()
        };
        self.txt(&self.last_reason, 380.0, 138.0, 22.0, CRIMSON);
        self.txt(&title, 280.0, 192.0, 52.0, INK);

        let st = self.player.stats;
        let acc = if st.thrown > 0 { ((st.landed as f32 / st.thrown as f32) * 100.0).round() as u32 } else { 0 };
        self.txt(
            &format!(
                "LANDED: {}   |   ACCURACY: {}%   |   MAX COMBO: {} HIT   |   COUNTERS/PUNISH: {}/{}",
                st.landed, acc, st.max_combo.max(1), st.counters, st.punishes
            ),
            205.0,
            258.0,
            20.0,
            INK,
        );

        if let Some(sess) = &self.net_session {
            if !sess.local_rematch {
                let next_name = fighter_config_by_id(sess.local_id, true).short_name;
                self.draw_menu_button(
                    360.0,
                    294.0,
                    380.0,
                    38.0,
                    &format!("[TAB] NEXT BOXER: {next_name}"),
                    false,
                    false,
                );
            }
            if sess.local_rematch && !sess.remote_rematch {
                self.txt("WAITING FOR OPPONENT TO ACCEPT REMATCH...", 310.0, 316.0, 22.0, CRIMSON);
            } else if sess.remote_rematch && !sess.local_rematch {
                self.txt("OPPONENT WANTS A REMATCH!", 390.0, 286.0, 20.0, DARKGREEN);
            }
        }

        let has_next = self.last_player_won
            && self.tournament_mode
            && self.bout_index + 1 < self.tournament_roster.len();
        let mut labels: Vec<String> = Vec::new();
        if has_next {
            let next_id = self.tournament_roster[self.bout_index + 1];
            labels.push(format!("NEXT: {}", fighter_config_by_id(next_id, false).short_name));
        }
        if let Some(sess) = &self.net_session {
            labels.push(if sess.local_rematch { "WAITING...".into() } else { "REMATCH".into() });
        } else {
            labels.push("REMATCH".into());
        }
        labels.push("SAVE REPLAY".into());
        labels.push("MAIN MENU".into());

        let bw = 166.0;
        let gap = 14.0;
        let total_w = labels.len() as f32 * bw + (labels.len() as f32 - 1.0) * gap;
        let start_x = (VIRTUAL_W - total_w) * 0.5;
        for (i, lbl) in labels.iter().enumerate() {
            self.draw_menu_button(start_x + i as f32 * (bw + gap), 356.0, bw, 52.0, lbl, self.menu_idx == i, i == 0);
        }
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "HAJIME NO IPPO — Korakuen Hall Boxing (Native)".to_string(),
        window_width: 1220,
        window_height: 700,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut app = GameApp::new();
    loop {
        let dt = get_frame_time();
        app.update(dt);
        app.draw();
        next_frame().await;
    }
}
