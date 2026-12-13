use crate::data::{FighterId, MoveId};
use crate::fighter::FighterInput;
use macroquad::prelude::{
    get_last_key_pressed, is_key_down, is_key_pressed, set_fullscreen, KeyCode,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

// =========================================================================
// NATIVE WIN32 GAMEPAD LAYER (XInput 1.4 + WinMM joyGetPosEx fallback)
// Zero COM/WinRT conflicts — works with Xbox, PlayStation DualSense/DS4, and USB pads!
// =========================================================================
#[repr(C)]
#[derive(Default, Copy, Clone)]
struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct XInputState {
    packet_number: u32,
    gamepad: XInputGamepad,
}

#[repr(C)]
#[derive(Default, Copy, Clone)]
struct JoyInfoEx {
    dw_size: u32,
    dw_flags: u32,
    dw_xpos: u32,
    dw_ypos: u32,
    dw_zpos: u32,
    dw_rpos: u32,
    dw_upos: u32,
    dw_vpos: u32,
    dw_buttons: u32,
    dw_button_number: u32,
    dw_pov: u32,
    dw_reserved1: u32,
    dw_reserved2: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryA(lpLibFileName: *const u8) -> *mut std::ffi::c_void;
    fn GetProcAddress(hModule: *mut std::ffi::c_void, lpProcName: *const u8) -> *const std::ffi::c_void;
}

#[repr(C)]
struct XInputVibration {
    w_left_motor_speed: u16,
    w_right_motor_speed: u16,
}

type XInputGetStateFn = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
type XInputSetStateFn = unsafe extern "system" fn(u32, *const XInputVibration) -> u32;

fn load_xinput_fns() -> (Option<XInputGetStateFn>, Option<XInputSetStateFn>) {
    for dll in [b"xinput1_4.dll\0".as_ptr(), b"xinput1_3.dll\0".as_ptr(), b"xinput9_1_0.dll\0".as_ptr()] {
        let h = unsafe { LoadLibraryA(dll) };
        if !h.is_null() {
            let p_get = unsafe { GetProcAddress(h, b"XInputGetState\0".as_ptr()) };
            if !p_get.is_null() {
                let p_set = unsafe { GetProcAddress(h, b"XInputSetState\0".as_ptr()) };
                let get_fn = unsafe { std::mem::transmute::<*const std::ffi::c_void, XInputGetStateFn>(p_get) };
                let set_fn = if !p_set.is_null() {
                    Some(unsafe { std::mem::transmute::<*const std::ffi::c_void, XInputSetStateFn>(p_set) })
                } else {
                    None
                };
                return (Some(get_fn), set_fn);
            }
        }
    }
    (None, None)
}

#[repr(C)]
struct JoyCapsA {
    w_mid: u16,
    w_pid: u16,
    sz_pname: [u8; 32],
    _rest: [u8; 368],
}

impl Default for JoyCapsA {
    fn default() -> Self {
        Self {
            w_mid: 0,
            w_pid: 0,
            sz_pname: [0; 32],
            _rest: [0; 368],
        }
    }
}

#[link(name = "winmm")]
extern "system" {
    fn joyGetPosEx(uJoyID: u32, pji: *mut JoyInfoEx) -> u32;
    fn joyGetDevCapsA(uJoyID: u32, pjc: *mut JoyCapsA, cbjc: u32) -> u32;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerBrand {
    None,
    Xbox,
    PlayStation,
}

fn detect_winmm_brand(slot: u32) -> ControllerBrand {
    let mut caps = JoyCapsA::default();
    let res = unsafe { joyGetDevCapsA(slot, &mut caps, std::mem::size_of::<JoyCapsA>() as u32) };
    if res != 0 {
        return ControllerBrand::None;
    }
    // Sony Interactive Entertainment USB Vendor ID = 0x054C
    if caps.w_mid == 0x054C {
        return ControllerBrand::PlayStation;
    }
    let end = caps.sz_pname.iter().position(|&c| c == 0).unwrap_or(caps.sz_pname.len());
    let name = String::from_utf8_lossy(&caps.sz_pname[..end]).to_lowercase();
    if name.contains("dualshock")
        || name.contains("dualsense")
        || name.contains("playstation")
        || name.contains("wireless controller")
        || name.contains("sony")
        || name.contains("ps4")
        || name.contains("ps5")
    {
        ControllerBrand::PlayStation
    } else if name.contains("xbox") || name.contains("xinput") || caps.w_mid == 0x045E {
        ControllerBrand::Xbox
    } else {
        ControllerBrand::Xbox
    }
}

fn any_sony_pad_connected() -> bool {
    for slot in 0..8u32 {
        if detect_winmm_brand(slot) == ControllerBrand::PlayStation {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PadBtn {
    South,
    East,
    West,
    North,
    LeftTrigger,
    RightTrigger,
    LeftTrigger2,
    RightTrigger2,
    Start,
    Select,
    DPadLeft,
    DPadRight,
    DPadUp,
    DPadDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionId {
    Left,
    Right,
    Guard,
    Weave,
    Jab,
    Liver,
    Gazelle,
    Dempsey,
    Pause,
}

pub const ALL_ACTIONS: [(ActionId, &str); 9] = [
    (ActionId::Left, "Move Left"),
    (ActionId::Right, "Move Right"),
    (ActionId::Guard, "Peek-a-Boo Guard"),
    (ActionId::Weave, "Weave Dash"),
    (ActionId::Jab, "Left Jab"),
    (ActionId::Liver, "Liver Blow / Hook"),
    (ActionId::Gazelle, "Gazelle Punch"),
    (ActionId::Dempsey, "Dempsey Roll"),
    (ActionId::Pause, "Pause / Menu"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSettings {
    pub fullscreen: bool,
    pub muted: bool,
    #[serde(default)]
    pub bgm_muted: bool,
    pub keys: [String; 9],
    pub pad: [String; 9],
}

impl Default for SavedSettings {
    fn default() -> Self {
        Self {
            fullscreen: false,
            muted: false,
            bgm_muted: false,
            keys: [
                "A".into(),
                "D".into(),
                "S".into(),
                "Space".into(),
                "J".into(),
                "K".into(),
                "L".into(),
                "U".into(),
                "P".into(),
            ],
            pad: [
                "DPadLeft".into(),
                "DPadRight".into(),
                "LeftTrigger".into(),
                "South".into(),
                "West".into(),
                "North".into(),
                "East".into(),
                "RightTrigger".into(),
                "Start".into(),
            ],
        }
    }
}

pub fn action_index(a: ActionId) -> usize {
    match a {
        ActionId::Left => 0,
        ActionId::Right => 1,
        ActionId::Guard => 2,
        ActionId::Weave => 3,
        ActionId::Jab => 4,
        ActionId::Liver => 5,
        ActionId::Gazelle => 6,
        ActionId::Dempsey => 7,
        ActionId::Pause => 8,
    }
}

pub fn key_to_str(k: KeyCode) -> String {
    format!("{k:?}")
}

pub fn str_to_key(s: &str) -> KeyCode {
    match s {
        "A" => KeyCode::A, "B" => KeyCode::B, "C" => KeyCode::C, "D" => KeyCode::D,
        "E" => KeyCode::E, "F" => KeyCode::F, "G" => KeyCode::G, "H" => KeyCode::H,
        "I" => KeyCode::I, "J" => KeyCode::J, "K" => KeyCode::K, "L" => KeyCode::L,
        "M" => KeyCode::M, "N" => KeyCode::N, "O" => KeyCode::O, "P" => KeyCode::P,
        "Q" => KeyCode::Q, "R" => KeyCode::R, "S" => KeyCode::S, "T" => KeyCode::T,
        "U" => KeyCode::U, "V" => KeyCode::V, "W" => KeyCode::W, "X" => KeyCode::X,
        "Y" => KeyCode::Y, "Z" => KeyCode::Z,
        "Space" => KeyCode::Space, "Enter" => KeyCode::Enter, "Escape" => KeyCode::Escape,
        "Left" => KeyCode::Left, "Right" => KeyCode::Right, "Up" => KeyCode::Up, "Down" => KeyCode::Down,
        "LeftShift" => KeyCode::LeftShift, "RightShift" => KeyCode::RightShift,
        _ => KeyCode::Space,
    }
}

#[allow(dead_code)]
pub fn pad_to_label(s: &str) -> &str {
    match s {
        "South" => "A / Cross",
        "East" => "B / Circle",
        "West" => "X / Square",
        "North" => "Y / Triangle",
        "LeftTrigger" => "LB / L1",
        "RightTrigger" => "RB / R1",
        "LeftTrigger2" => "LT / L2",
        "RightTrigger2" => "RT / R2",
        "Start" => "Start",
        "Select" => "Back / Select",
        "DPadLeft" => "D-Pad Left",
        "DPadRight" => "D-Pad Right",
        "DPadUp" => "D-Pad Up",
        "DPadDown" => "D-Pad Down",
        other => other,
    }
}

pub fn pad_to_label_for<'a>(s: &'a str, brand: ControllerBrand) -> &'a str {
    match brand {
        ControllerBrand::PlayStation => match s {
            "South" => "Cross",
            "East" => "Circle",
            "West" => "Square",
            "North" => "Triangle",
            "LeftTrigger" => "L1",
            "RightTrigger" => "R1",
            "LeftTrigger2" => "L2",
            "RightTrigger2" => "R2",
            "Start" => "Options",
            "Select" => "Share",
            "DPadLeft" => "D-Pad Left",
            "DPadRight" => "D-Pad Right",
            "DPadUp" => "D-Pad Up",
            "DPadDown" => "D-Pad Down",
            other => other,
        },
        _ => match s {
            "South" => "A",
            "East" => "B",
            "West" => "X",
            "North" => "Y",
            "LeftTrigger" => "LB",
            "RightTrigger" => "RB",
            "LeftTrigger2" => "LT",
            "RightTrigger2" => "RT",
            "Start" => "Start",
            "Select" => "Back",
            "DPadLeft" => "D-Pad Left",
            "DPadRight" => "D-Pad Right",
            "DPadUp" => "D-Pad Up",
            "DPadDown" => "D-Pad Down",
            other => other,
        },
    }
}

pub fn key_to_icon_key(s: &str) -> &'static str {
    match s {
        "A" | "a" => "a",
        "B" | "b" => "b",
        "C" | "c" => "c",
        "D" | "d" => "d",
        "E" | "e" => "e",
        "F" | "f" => "f",
        "G" | "g" => "g",
        "H" | "h" => "h",
        "I" | "i" => "i",
        "J" | "j" => "j",
        "K" | "k" => "k",
        "L" | "l" => "l",
        "M" | "m" => "m",
        "N" | "n" => "n",
        "O" | "o" => "o",
        "P" | "p" => "p",
        "Q" | "q" => "q",
        "R" | "r" => "r",
        "S" | "s" => "s",
        "T" | "t" => "t",
        "U" | "u" => "u",
        "V" | "v" => "v",
        "W" | "w" => "w",
        "X" | "x" => "x",
        "Y" | "y" => "y",
        "Z" | "z" => "z",
        "0" | "Key0" => "0",
        "1" | "Key1" => "1",
        "2" | "Key2" => "2",
        "3" | "Key3" => "3",
        "4" | "Key4" => "4",
        "5" | "Key5" => "5",
        "6" | "Key6" => "6",
        "7" | "Key7" => "7",
        "8" | "Key8" => "8",
        "9" | "Key9" => "9",
        "Space" | "SPACE" => "space",
        "LShift" | "RShift" | "LeftShift" | "RightShift" | "Shift" => "shift",
        "LCtrl" | "RCtrl" | "LeftControl" | "RightControl" | "Ctrl" => "ctrl",
        "LAlt" | "RAlt" | "LeftAlt" | "RightAlt" | "Alt" => "alt",
        "Enter" | "ENTER" => "enter",
        "Escape" | "Esc" | "ESC" => "escape",
        "Tab" | "TAB" => "tab",
        "Backspace" | "BACKSPACE" => "backspace",
        "Left" => "arrow_left",
        "Right" => "arrow_right",
        "Up" => "arrow_up",
        "Down" => "arrow_down",
        "," | "Comma" => "comma",
        "." | "Period" => "period",
        "/" | "Slash" => "slash_forward",
        ";" | "Semicolon" => "semicolon",
        "'" | "Apostrophe" => "apostrophe",
        "[" | "LeftBracket" => "bracket_open",
        "]" | "RightBracket" => "bracket_close",
        "-" | "Minus" => "minus",
        "=" | "Equal" => "equals",
        _ => "outline",
    }
}

pub fn pad_to_icon_key(s: &str) -> Option<&'static str> {
    match s {
        "South" => Some("south"),
        "East" => Some("east"),
        "West" => Some("west"),
        "North" => Some("north"),
        "LeftTrigger" => Some("lb"),
        "RightTrigger" => Some("rb"),
        "LeftTrigger2" => Some("lt"),
        "RightTrigger2" => Some("rt"),
        "Start" => Some("start"),
        "DPadLeft" => Some("dpad_left"),
        "DPadRight" => Some("dpad_right"),
        _ => None,
    }
}

pub fn str_to_btn(s: &str) -> PadBtn {
    match s {
        "South" => PadBtn::South,
        "East" => PadBtn::East,
        "West" => PadBtn::West,
        "North" => PadBtn::North,
        "LeftTrigger" => PadBtn::LeftTrigger,
        "RightTrigger" => PadBtn::RightTrigger,
        "LeftTrigger2" => PadBtn::LeftTrigger2,
        "RightTrigger2" => PadBtn::RightTrigger2,
        "Start" => PadBtn::Start,
        "Select" => PadBtn::Select,
        "DPadLeft" => PadBtn::DPadLeft,
        "DPadRight" => PadBtn::DPadRight,
        "DPadUp" => PadBtn::DPadUp,
        "DPadDown" => PadBtn::DPadDown,
        _ => PadBtn::South,
    }
}

#[derive(Debug, Default, Clone)]
pub struct MenuNav {
    pub nav_x: i8,
    pub nav_y: i8,
    pub confirm: bool,
    pub back: bool,
}

pub struct InputManager {
    pub settings: SavedSettings,
    pub pad_name: Option<String>,
    pub pad_brand: ControllerBrand,
    xinput_fn: Option<XInputGetStateFn>,
    xinput_set_fn: Option<XInputSetStateFn>,
    rumble_timer: f32,
    pad_down: HashSet<PadBtn>,
    prev_pad_down: HashSet<PadBtn>,
    pad_pressed_this_frame: HashSet<PadBtn>,
    stick_x: f32,
    stick_y: f32,
    prev_stick_dir: (i8, i8),

    // Second controller (for Local 2P Versus!)
    pub p2_pad_name: Option<String>,
    p2_pad_down: HashSet<PadBtn>,
    p2_prev_pad_down: HashSet<PadBtn>,
    p2_pad_pressed: HashSet<PadBtn>,
    p2_stick_x: f32,
    p2_stick_y: f32,

    // 8-frame (~133ms) fighting-game timed input buffer!
    pub buf_attack: Option<MoveId>,
    pub buf_attack_timer: f32,
    pub buf_weave: bool,
    pub buf_weave_timer: f32,
    pub buf_dempsey: bool,
    pub buf_dempsey_timer: f32,
}

impl InputManager {
    pub fn new() -> Self {
        let settings = Self::load_settings();
        if settings.fullscreen {
            set_fullscreen(true);
        }
        let (xinput_fn, xinput_set_fn) = load_xinput_fns();
        Self {
            settings,
            pad_name: None,
            pad_brand: ControllerBrand::None,
            xinput_fn,
            xinput_set_fn,
            rumble_timer: 0.0,
            pad_down: HashSet::new(),
            prev_pad_down: HashSet::new(),
            pad_pressed_this_frame: HashSet::new(),
            stick_x: 0.0,
            stick_y: 0.0,
            prev_stick_dir: (0, 0),
            p2_pad_name: None,
            p2_pad_down: HashSet::new(),
            p2_prev_pad_down: HashSet::new(),
            p2_pad_pressed: HashSet::new(),
            p2_stick_x: 0.0,
            p2_stick_y: 0.0,
            buf_attack: None,
            buf_attack_timer: 0.0,
            buf_weave: false,
            buf_weave_timer: 0.0,
            buf_dempsey: false,
            buf_dempsey_timer: 0.0,
        }
    }

    pub fn trigger_rumble(&mut self, low: f32, high: f32, dur: f32) {
        let Some(set_fn) = self.xinput_set_fn else { return };
        let vib = XInputVibration {
            w_left_motor_speed: (low.clamp(0.0, 1.0) * 65535.0) as u16,
            w_right_motor_speed: (high.clamp(0.0, 1.0) * 65535.0) as u16,
        };
        unsafe {
            set_fn(0, &vib);
        }
        self.rumble_timer = self.rumble_timer.max(dur);
    }

    pub fn tick_rumble(&mut self, dt: f32) {
        if self.rumble_timer > 0.0 {
            self.rumble_timer = (self.rumble_timer - dt).max(0.0);
            if self.rumble_timer == 0.0 {
                if let Some(set_fn) = self.xinput_set_fn {
                    let zero = XInputVibration { w_left_motor_speed: 0, w_right_motor_speed: 0 };
                    unsafe {
                        set_fn(0, &zero);
                    }
                }
            }
        }
    }

    fn settings_path() -> PathBuf {
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("settings.json")
    }

    fn load_settings() -> SavedSettings {
        if let Ok(raw) = fs::read_to_string(Self::settings_path()) {
            if let Ok(parsed) = serde_json::from_str::<SavedSettings>(&raw) {
                return parsed;
            }
        }
        SavedSettings::default()
    }

    pub fn save_settings(&self) {
        if let Ok(txt) = serde_json::to_string_pretty(&self.settings) {
            let _ = fs::write(Self::settings_path(), txt);
        }
    }

    pub fn set_fullscreen_mode(&mut self, fs_on: bool) {
        self.settings.fullscreen = fs_on;
        set_fullscreen(fs_on);
        self.save_settings();
    }

    pub fn reset_defaults(&mut self) {
        self.settings = SavedSettings::default();
        set_fullscreen(false);
        self.save_settings();
    }

    pub fn poll_events(&mut self) {
        self.pad_pressed_this_frame.clear();
        let mut curr = HashSet::new();
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let mut found_name: Option<String> = None;
        let mut found_brand = ControllerBrand::None;

        // 1. Try XInput slots 0..4 first (first active = P1, second active = P2!)
        self.p2_pad_pressed.clear();
        let mut p2_curr = HashSet::new();
        let mut p2_sx = 0.0f32;
        let mut p2_sy = 0.0f32;
        let mut p2_found: Option<String> = None;

        if let Some(xinput_get_state) = self.xinput_fn {
            for slot in 0..4u32 {
                let mut st = XInputState::default();
                let res = unsafe { xinput_get_state(slot, &mut st) };
                if res == 0 {
                    let g = st.gamepad;
                    let fill_pad = |set: &mut HashSet<PadBtn>| {
                        if g.buttons & 0x0001 != 0 { set.insert(PadBtn::DPadUp); }
                        if g.buttons & 0x0002 != 0 { set.insert(PadBtn::DPadDown); }
                        if g.buttons & 0x0004 != 0 { set.insert(PadBtn::DPadLeft); }
                        if g.buttons & 0x0008 != 0 { set.insert(PadBtn::DPadRight); }
                        if g.buttons & 0x0010 != 0 { set.insert(PadBtn::Start); }
                        if g.buttons & 0x0020 != 0 { set.insert(PadBtn::Select); }
                        if g.buttons & 0x0100 != 0 { set.insert(PadBtn::LeftTrigger); }
                        if g.buttons & 0x0200 != 0 { set.insert(PadBtn::RightTrigger); }
                        if g.buttons & 0x1000 != 0 { set.insert(PadBtn::South); }
                        if g.buttons & 0x2000 != 0 { set.insert(PadBtn::East); }
                        if g.buttons & 0x4000 != 0 { set.insert(PadBtn::West); }
                        if g.buttons & 0x8000 != 0 { set.insert(PadBtn::North); }
                        if g.left_trigger > 80 { set.insert(PadBtn::LeftTrigger2); }
                        if g.right_trigger > 80 { set.insert(PadBtn::RightTrigger2); }
                    };
                    if found_name.is_none() {
                        found_brand = if any_sony_pad_connected() {
                            ControllerBrand::PlayStation
                        } else {
                            ControllerBrand::Xbox
                        };
                        found_name = Some(match found_brand {
                            ControllerBrand::PlayStation => format!("PlayStation Controller #{}", slot + 1),
                            _ => format!("Xbox Controller #{}", slot + 1),
                        });
                        sx = (g.thumb_lx as f32) / 32768.0;
                        sy = (g.thumb_ly as f32) / 32768.0;
                        fill_pad(&mut curr);
                    } else if p2_found.is_none() {
                        p2_found = Some(format!("XInput Controller #{}", slot + 1));
                        p2_sx = (g.thumb_lx as f32) / 32768.0;
                        p2_sy = (g.thumb_ly as f32) / 32768.0;
                        fill_pad(&mut p2_curr);
                        break;
                    }
                }
            }
        }
        self.p2_pad_name = p2_found;
        self.p2_stick_x = if p2_sx.abs() < 0.20 { 0.0 } else { p2_sx };
        self.p2_stick_y = if p2_sy.abs() < 0.20 { 0.0 } else { p2_sy };
        for b in &p2_curr {
            if !self.p2_prev_pad_down.contains(b) {
                self.p2_pad_pressed.insert(*b);
            }
        }
        self.p2_prev_pad_down = p2_curr.clone();
        self.p2_pad_down = p2_curr;

        // 2. Fallback: WinMM joyGetPosEx (PlayStation DualSense/DS4, Switch Pro, DirectInput USB!)
        if found_name.is_none() {
            for slot in 0..8u32 {
                let mut ji = JoyInfoEx {
                    dw_size: std::mem::size_of::<JoyInfoEx>() as u32,
                    dw_flags: 0x0000_00FF, // JOY_RETURNALL
                    ..Default::default()
                };
                let res = unsafe { joyGetPosEx(slot, &mut ji) };
                if res == 0 {
                    found_brand = detect_winmm_brand(slot);
                    if found_brand == ControllerBrand::None {
                        found_brand = ControllerBrand::Xbox;
                    }
                    found_name = Some(match found_brand {
                        ControllerBrand::PlayStation => format!("PlayStation Controller #{}", slot + 1),
                        _ => format!("Xbox / USB Controller #{}", slot + 1),
                    });
                    sx = (ji.dw_xpos as f32 - 32767.5) / 32767.5;
                    sy = -(ji.dw_ypos as f32 - 32767.5) / 32767.5; // +1 = Up, -1 = Down

                    let b = ji.dw_buttons;
                    if b & (1 << 0) != 0 { curr.insert(PadBtn::West); }  // Square
                    if b & (1 << 1) != 0 { curr.insert(PadBtn::South); } // Cross
                    if b & (1 << 2) != 0 { curr.insert(PadBtn::East); }  // Circle
                    if b & (1 << 3) != 0 { curr.insert(PadBtn::North); } // Triangle
                    if b & (1 << 4) != 0 { curr.insert(PadBtn::LeftTrigger); }
                    if b & (1 << 5) != 0 { curr.insert(PadBtn::RightTrigger); }
                    if b & (1 << 6) != 0 { curr.insert(PadBtn::LeftTrigger2); }
                    if b & (1 << 7) != 0 { curr.insert(PadBtn::RightTrigger2); }
                    if b & (1 << 8) != 0 { curr.insert(PadBtn::Select); }
                    if b & (1 << 9) != 0 { curr.insert(PadBtn::Start); }

                    if ji.dw_pov < 36000 {
                        let pov = ji.dw_pov;
                        if pov <= 4500 || pov >= 31500 { curr.insert(PadBtn::DPadUp); }
                        if (4500..=13500).contains(&pov) { curr.insert(PadBtn::DPadRight); }
                        if (13500..=22500).contains(&pov) { curr.insert(PadBtn::DPadDown); }
                        if (22500..=31500).contains(&pov) { curr.insert(PadBtn::DPadLeft); }
                    }
                    break;
                }
            }
        }

        self.pad_name = found_name;
        self.pad_brand = found_brand;
        self.stick_x = sx;
        self.stick_y = sy;

        for &b in &curr {
            if !self.prev_pad_down.contains(&b) {
                self.pad_pressed_this_frame.insert(b);
            }
        }
        self.prev_pad_down = self.pad_down.clone();
        self.pad_down = curr;
        // Keep prev_pad_down synced to current frame after computing edges
        self.prev_pad_down = self.pad_down.clone();
    }

    pub fn capture_rebind_key(&self) -> Option<KeyCode> {
        get_last_key_pressed()
    }

    pub fn capture_rebind_pad(&self) -> Option<String> {
        self.pad_pressed_this_frame.iter().next().map(|b| format!("{b:?}"))
    }

    fn key_for(&self, a: ActionId) -> KeyCode {
        str_to_key(&self.settings.keys[action_index(a)])
    }

    fn btn_for(&self, a: ActionId) -> PadBtn {
        str_to_btn(&self.settings.pad[action_index(a)])
    }

    pub fn poll_menu_nav(&mut self) -> MenuNav {
        let sx: i8 = if self.stick_x < -0.55 { -1 } else if self.stick_x > 0.55 { 1 } else { 0 };
        let sy: i8 = if self.stick_y > 0.55 { -1 } else if self.stick_y < -0.55 { 1 } else { 0 };

        let mut nav_x = 0;
        let mut nav_y = 0;
        if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A)
            || self.pad_pressed_this_frame.contains(&PadBtn::DPadLeft)
            || (sx == -1 && self.prev_stick_dir.0 != -1)
        {
            nav_x = -1;
        }
        if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D)
            || self.pad_pressed_this_frame.contains(&PadBtn::DPadRight)
            || (sx == 1 && self.prev_stick_dir.0 != 1)
        {
            nav_x = 1;
        }
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W)
            || self.pad_pressed_this_frame.contains(&PadBtn::DPadUp)
            || (sy == -1 && self.prev_stick_dir.1 != -1)
        {
            nav_y = -1;
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S)
            || self.pad_pressed_this_frame.contains(&PadBtn::DPadDown)
            || (sy == 1 && self.prev_stick_dir.1 != 1)
        {
            nav_y = 1;
        }
        self.prev_stick_dir = (sx, sy);

        MenuNav {
            nav_x,
            nav_y,
            confirm: is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::Space)
                || self.pad_pressed_this_frame.contains(&PadBtn::South)
                || self.pad_pressed_this_frame.contains(&PadBtn::Start),
            back: is_key_pressed(KeyCode::Escape)
                || self.pad_pressed_this_frame.contains(&PadBtn::East),
        }
    }

    pub fn pause_pressed(&self) -> bool {
        is_key_pressed(self.key_for(ActionId::Pause))
            || is_key_pressed(KeyCode::Escape)
            || self.pad_pressed_this_frame.contains(&self.btn_for(ActionId::Pause))
    }

    pub fn any_mash_pressed(&self) -> bool {
        is_key_pressed(self.key_for(ActionId::Weave))
            || is_key_pressed(self.key_for(ActionId::Jab))
            || is_key_pressed(self.key_for(ActionId::Liver))
            || is_key_pressed(KeyCode::Space)
            || !self.pad_pressed_this_frame.is_empty()
    }

    pub fn clear_buffer(&mut self) {
        self.buf_attack = None;
        self.buf_attack_timer = 0.0;
        self.buf_weave = false;
        self.buf_weave_timer = 0.0;
        self.buf_dempsey = false;
        self.buf_dempsey_timer = 0.0;
    }

    pub fn decay_buffer(&mut self, dt: f32) {
        if self.buf_attack_timer > 0.0 {
            self.buf_attack_timer = (self.buf_attack_timer - dt).max(0.0);
            if self.buf_attack_timer == 0.0 {
                self.buf_attack = None;
            }
        }
        if self.buf_weave_timer > 0.0 {
            self.buf_weave_timer = (self.buf_weave_timer - dt).max(0.0);
            if self.buf_weave_timer == 0.0 {
                self.buf_weave = false;
            }
        }
        if self.buf_dempsey_timer > 0.0 {
            self.buf_dempsey_timer = (self.buf_dempsey_timer - dt).max(0.0);
            if self.buf_dempsey_timer == 0.0 {
                self.buf_dempsey = false;
            }
        }
    }

    pub fn sample_combat_input(&mut self, fighter_id: FighterId, allow_buffer: bool) -> FighterInput {
        const BUF_WIN: f32 = 8.0 / 60.0;
        let down = is_key_down(KeyCode::LeftShift)
            || is_key_down(KeyCode::C)
            || is_key_down(KeyCode::Down)
            || self.pad_down.contains(&PadBtn::DPadDown)
            || self.stick_y < -0.45;

        if allow_buffer {
            let light_p = is_key_pressed(self.key_for(ActionId::Jab))
                || self.pad_pressed_this_frame.contains(&self.btn_for(ActionId::Jab));
            let med_p = is_key_pressed(self.key_for(ActionId::Liver))
                || self.pad_pressed_this_frame.contains(&self.btn_for(ActionId::Liver));
            let heavy_p = is_key_pressed(self.key_for(ActionId::Gazelle))
                || self.pad_pressed_this_frame.contains(&self.btn_for(ActionId::Gazelle));
            let clinch_p = is_key_pressed(KeyCode::G)
                || self.pad_pressed_this_frame.contains(&PadBtn::LeftTrigger)
                || (light_p && med_p);

            if clinch_p {
                self.buf_attack = Some(MoveId::Clinch);
                self.buf_attack_timer = BUF_WIN;
            } else if light_p {
                self.buf_attack = Some(if down {
                    fighter_id.low_light_move()
                } else {
                    fighter_id.light_move()
                });
                self.buf_attack_timer = BUF_WIN;
            } else if med_p {
                self.buf_attack = Some(fighter_id.med_move());
                self.buf_attack_timer = BUF_WIN;
            } else if heavy_p {
                self.buf_attack = Some(fighter_id.heavy_move());
                self.buf_attack_timer = BUF_WIN;
            }
            if is_key_pressed(self.key_for(ActionId::Dempsey))
                || is_key_pressed(KeyCode::E)
                || self.pad_pressed_this_frame.contains(&self.btn_for(ActionId::Dempsey))
                || self.pad_pressed_this_frame.contains(&PadBtn::RightTrigger2)
            {
                self.buf_dempsey = true;
                self.buf_dempsey_timer = BUF_WIN;
            }
            if is_key_pressed(self.key_for(ActionId::Weave))
                || is_key_pressed(KeyCode::W)
                || is_key_pressed(KeyCode::Up)
                || self.pad_pressed_this_frame.contains(&self.btn_for(ActionId::Weave))
            {
                self.buf_weave = true;
                self.buf_weave_timer = BUF_WIN;
            }
        }

        let mut move_x: i8 = 0;
        if is_key_down(self.key_for(ActionId::Left))
            || is_key_down(KeyCode::Left)
            || self.pad_down.contains(&self.btn_for(ActionId::Left))
            || self.stick_x < -0.35
        {
            move_x -= 1;
        }
        if is_key_down(self.key_for(ActionId::Right))
            || is_key_down(KeyCode::Right)
            || self.pad_down.contains(&self.btn_for(ActionId::Right))
            || self.stick_x > 0.35
        {
            move_x += 1;
        }

        let guard = is_key_down(self.key_for(ActionId::Guard))
            || self.pad_down.contains(&self.btn_for(ActionId::Guard))
            || self.pad_down.contains(&PadBtn::LeftTrigger2);

        FighterInput {
            move_x,
            down,
            guard,
            weave: self.buf_weave,
            attack: self.buf_attack,
            dempsey: self.buf_dempsey,
        }
    }

    /// Player 2 local combat input (Controller Slot #2 OR Keyboard P2: Arrows/Numpad + N/M/,/.)
    pub fn sample_p2_combat_input(&self, fighter_id: FighterId) -> FighterInput {
        let mut move_x: i8 = 0;
        if is_key_down(KeyCode::Left)
            || self.p2_pad_down.contains(&PadBtn::DPadLeft)
            || self.p2_stick_x < -0.35
        {
            move_x -= 1;
        }
        if is_key_down(KeyCode::Right)
            || self.p2_pad_down.contains(&PadBtn::DPadRight)
            || self.p2_stick_x > 0.35
        {
            move_x += 1;
        }
        let down = is_key_down(KeyCode::Down)
            || self.p2_pad_down.contains(&PadBtn::DPadDown)
            || self.p2_stick_y < -0.45;
        let guard = is_key_down(KeyCode::RightShift)
            || is_key_down(KeyCode::Kp0)
            || self.p2_pad_down.contains(&self.btn_for(ActionId::Guard))
            || self.p2_pad_down.contains(&PadBtn::LeftTrigger2);
        let weave = is_key_pressed(KeyCode::Up)
            || is_key_pressed(KeyCode::RightControl)
            || self.p2_pad_pressed.contains(&self.btn_for(ActionId::Weave));
        let light_p = is_key_pressed(KeyCode::Kp1)
            || is_key_pressed(KeyCode::N)
            || self.p2_pad_pressed.contains(&self.btn_for(ActionId::Jab));
        let med_p = is_key_pressed(KeyCode::Kp2)
            || is_key_pressed(KeyCode::M)
            || self.p2_pad_pressed.contains(&self.btn_for(ActionId::Liver));
        let heavy_p = is_key_pressed(KeyCode::Kp3)
            || is_key_pressed(KeyCode::Comma)
            || self.p2_pad_pressed.contains(&self.btn_for(ActionId::Gazelle));
        let clinch_p = is_key_pressed(KeyCode::Kp4)
            || is_key_pressed(KeyCode::Slash)
            || self.p2_pad_pressed.contains(&PadBtn::LeftTrigger)
            || (light_p && med_p);
        let dempsey = is_key_pressed(KeyCode::Kp5)
            || is_key_pressed(KeyCode::Period)
            || self.p2_pad_pressed.contains(&self.btn_for(ActionId::Dempsey))
            || self.p2_pad_pressed.contains(&PadBtn::RightTrigger2);

        let attack = if clinch_p {
            Some(MoveId::Clinch)
        } else if light_p {
            Some(if down {
                fighter_id.low_light_move()
            } else {
                fighter_id.light_move()
            })
        } else if med_p {
            Some(fighter_id.med_move())
        } else if heavy_p {
            Some(fighter_id.heavy_move())
        } else {
            None
        };

        FighterInput {
            move_x,
            down,
            guard,
            weave,
            attack,
            dempsey,
        }
    }

    pub fn p2_any_mash_pressed(&self) -> bool {
        is_key_pressed(KeyCode::Kp1)
            || is_key_pressed(KeyCode::N)
            || is_key_pressed(KeyCode::M)
            || !self.p2_pad_pressed.is_empty()
    }

    pub fn consume(&mut self, consumed: (bool, bool, bool)) {
        if consumed.0 {
            self.buf_attack = None;
            self.buf_attack_timer = 0.0;
        }
        if consumed.1 {
            self.buf_weave = false;
            self.buf_weave_timer = 0.0;
        }
        if consumed.2 {
            self.buf_dempsey = false;
            self.buf_dempsey_timer = 0.0;
        }
    }
}
