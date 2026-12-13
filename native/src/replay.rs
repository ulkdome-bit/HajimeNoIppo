use crate::ai::Difficulty;
use crate::data::MoveId;
use crate::fighter::FighterInput;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayFrameInput {
    pub f: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub p: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub o: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pm: bool, // player mash-to-get-up on this frame
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn default_player_id() -> String {
    "ippo".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayData {
    pub id: String,
    #[serde(default = "default_player_id")]
    pub player_id: String,
    pub bout_index: usize,
    pub opponent: String,
    pub opponent_id: String,
    pub difficulty: String,
    pub result: String,
    pub total_frames: usize,
    pub inputs: Vec<ReplayFrameInput>,
}

pub fn encode_input(inp: &FighterInput) -> String {
    let mut parts: Vec<&'static str> = Vec::new();
    if inp.move_x < 0 {
        parts.push("L");
    } else if inp.move_x > 0 {
        parts.push("R");
    }
    if inp.down {
        parts.push("D");
    }
    if inp.guard {
        parts.push("G");
    }
    if inp.weave {
        parts.push("W");
    }
    if let Some(atk) = inp.attack {
        parts.push(match atk {
            MoveId::Jab => "JAB",
            MoveId::BodyJab => "BJAB",
            MoveId::Liver => "LIVER",
            MoveId::BodyCounter => "BCTR",
            MoveId::WhipUpper => "WHIP",
            MoveId::TigerBody => "TBODY",
            MoveId::Gazelle => "GAZ",
            MoveId::Dempsey
            | MoveId::RedLightning
            | MoveId::ReaperBarrage
            | MoveId::TigerSmash
            | MoveId::HienFang
            | MoveId::BeetleUpper => "DEMP",
            MoveId::JoltCounter => "JOLT",
            MoveId::FlickerJab => "FLICK",
            MoveId::LowFlicker => "LFLICK",
            MoveId::ChoppingRight => "CHOP",
            MoveId::Smash => "SMASH",
            MoveId::Clinch => "CLINCH",
            MoveId::WolfUpper => "WUP",
            MoveId::WhiteFang => "WFANG",
            MoveId::HawkBody => "HBODY",
            MoveId::ChampCross => "CCROSS",
        });
    }
    if inp.dempsey {
        parts.push("DEMP");
    }
    parts.join("+")
}

pub fn decode_input(code: &str) -> FighterInput {
    let mut inp = FighterInput::default();
    if code.is_empty() {
        return inp;
    }
    for tok in code.split('+') {
        match tok {
            "L" => inp.move_x = -1,
            "R" => inp.move_x = 1,
            "D" => inp.down = true,
            "G" => inp.guard = true,
            "W" => inp.weave = true,
            "JAB" => inp.attack = Some(MoveId::Jab),
            "BJAB" => inp.attack = Some(MoveId::BodyJab),
            "LIVER" => inp.attack = Some(MoveId::Liver),
            "BCTR" => inp.attack = Some(MoveId::BodyCounter),
            "WHIP" => inp.attack = Some(MoveId::WhipUpper),
            "TBODY" => inp.attack = Some(MoveId::TigerBody),
            "GAZ" => inp.attack = Some(MoveId::Gazelle),
            "JOLT" => inp.attack = Some(MoveId::JoltCounter),
            "FLICK" => inp.attack = Some(MoveId::FlickerJab),
            "LFLICK" => inp.attack = Some(MoveId::LowFlicker),
            "CHOP" => inp.attack = Some(MoveId::ChoppingRight),
            "SMASH" => inp.attack = Some(MoveId::Smash),
            "CLINCH" => inp.attack = Some(MoveId::Clinch),
            "WUP" => inp.attack = Some(MoveId::WolfUpper),
            "WFANG" => inp.attack = Some(MoveId::WhiteFang),
            "HBODY" => inp.attack = Some(MoveId::HawkBody),
            "CCROSS" => inp.attack = Some(MoveId::ChampCross),
            "DEMP" => inp.dempsey = true,
            _ => {}
        }
    }
    inp
}

pub fn replays_dir() -> PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("replays")
}

pub struct ReplayRecorder {
    active: Option<ReplayData>,
    pub last_completed: Option<ReplayData>,
    pub frame_counter: usize,
}

impl ReplayRecorder {
    pub fn new() -> Self {
        Self {
            active: None,
            last_completed: None,
            frame_counter: 0,
        }
    }

    pub fn start(&mut self, bout_index: usize, player_id: &str, opponent: &str, opp_id: &str, diff: Difficulty) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.frame_counter = 0;
        self.active = Some(ReplayData {
            id: format!("replay_{player_id}_vs_{opp_id}_{ts}"),
            player_id: player_id.to_string(),
            bout_index,
            opponent: opponent.to_string(),
            opponent_id: opp_id.to_string(),
            difficulty: diff.as_str().to_string(),
            result: "IN PROGRESS".to_string(),
            total_frames: 0,
            inputs: Vec::with_capacity(2048),
        });
    }

    pub fn record_frame(&mut self, p_inp: Option<FighterInput>, o_inp: Option<FighterInput>, player_mash: bool) {
        let Some(rep) = &mut self.active else { return };
        let f = self.frame_counter;
        self.frame_counter += 1;
        rep.total_frames = self.frame_counter;

        let p_str = p_inp.map(|i| encode_input(&i)).unwrap_or_default();
        let o_str = o_inp.map(|i| encode_input(&i)).unwrap_or_default();

        // Only store frames where at least one input occurred — keeps replays compact & readable!
        if !p_str.is_empty() || !o_str.is_empty() || player_mash {
            rep.inputs.push(ReplayFrameInput {
                f,
                p: p_str,
                o: o_str,
                pm: player_mash,
            });
        }
    }

    pub fn finish(&mut self, result_summary: String) {
        if let Some(mut rep) = self.active.take() {
            rep.result = result_summary;
            self.last_completed = Some(rep);
        }
    }

    pub fn save_latest(&self) -> Option<String> {
        let target = self.last_completed.as_ref().or(self.active.as_ref())?;
        let dir = replays_dir();
        let _ = fs::create_dir_all(&dir);
        let path = dir.join(format!("{}.json", target.id));
        if let Ok(json) = serde_json::to_string_pretty(target) {
            if fs::write(&path, json).is_ok() {
                return Some(path.to_string_lossy().to_string());
            }
        }
        None
    }
}

#[allow(dead_code)]
pub struct ReplayEntry {
    pub path: PathBuf,
    pub data: ReplayData,
}

pub fn list_saved_replays() -> Vec<ReplayEntry> {
    let dir = replays_dir();
    let Ok(rd) = fs::read_dir(&dir) else { return Vec::new() };
    let mut entries: Vec<(PathBuf, std::time::SystemTime)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .map(|p| {
            let mtime = fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(UNIX_EPOCH);
            (p, mtime)
        })
        .collect();

    entries.sort_by(|a, b| b.1.cmp(&a.1));

    let mut out = Vec::new();
    for (path, _) in entries {
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(data) = serde_json::from_str::<ReplayData>(&raw) {
                out.push(ReplayEntry { path, data });
            }
        }
    }
    out
}

pub struct ReplayPlayer {
    pub data: ReplayData,
    pub frame: usize,
    cursor: usize,
    pub paused: bool,
    pub speed_idx: usize, // 0=0.25x, 1=0.5x, 2=1.0x, 3=2.0x
    pub last_p_str: String,
    pub last_o_str: String,
}

pub const REPLAY_SPEEDS: [f32; 4] = [0.25, 0.5, 1.0, 2.0];

impl ReplayPlayer {
    pub fn new(data: ReplayData) -> Self {
        Self {
            data,
            frame: 0,
            cursor: 0,
            paused: false,
            speed_idx: 2, // 1.0x default
            last_p_str: String::new(),
            last_o_str: String::new(),
        }
    }

    pub fn speed(&self) -> f32 {
        REPLAY_SPEEDS[self.speed_idx]
    }

    pub fn is_finished(&self) -> bool {
        self.frame >= self.data.total_frames
    }

    /// Fetch the exact recorded (player_input, opp_input, player_mash) for the current frame and advance!
    pub fn next_frame(&mut self) -> (FighterInput, FighterInput, bool) {
        let cur_f = self.frame;
        self.frame += 1;
        while self.cursor < self.data.inputs.len() && self.data.inputs[self.cursor].f < cur_f {
            self.cursor += 1;
        }
        if self.cursor < self.data.inputs.len() && self.data.inputs[self.cursor].f == cur_f {
            let rec = &self.data.inputs[self.cursor];
            self.cursor += 1;
            self.last_p_str = rec.p.clone();
            self.last_o_str = rec.o.clone();
            return (decode_input(&rec.p), decode_input(&rec.o), rec.pm);
        }
        self.last_p_str.clear();
        self.last_o_str.clear();
        (FighterInput::default(), FighterInput::default(), false)
    }
}
