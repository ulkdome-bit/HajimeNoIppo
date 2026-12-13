use crate::ai::RivalAI;
use crate::data::FPS;
use crate::fighter::{Fighter, FighterState, MatchStats};
use serde::Serialize;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
pub struct LogEvent {
    #[serde(rename = "type")]
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FighterSnap {
    pub x: i32,
    pub vx: i32,
    pub hp: i32,
    pub st: i32,
    pub sp: i32,
    pub kd: u32,
    pub st8: &'static str,
    pub mv: Option<&'static str>,
    pub ph: Option<&'static str>,
    pub mf: i32,
    pub sf: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct FrameLog {
    pub f: usize,
    pub t: f32,
    pub r: u32,
    pub rt: f32,
    pub dist: i32,
    pub p: FighterSnap,
    pub o: FighterSnap,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ev: Option<Vec<LogEvent>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MatchResultLog {
    pub winner: String,
    pub player_won: bool,
    pub reason: String,
    pub round: u32,
    pub player_stats: MatchStats,
}

#[derive(Debug, Clone, Serialize)]
pub struct MatchLog {
    pub id: String,
    pub difficulty: String,
    pub player: String,
    pub opponent: String,
    pub opponent_id: String,
    pub total_frames: usize,
    pub event_frames: Vec<usize>,
    pub result: Option<MatchResultLog>,
    pub frames: Vec<FrameLog>,
}

#[allow(dead_code)]
pub struct DebugLogger {
    active: Option<MatchLog>,
    pub last_completed: Option<MatchLog>,
    pending_events: Vec<LogEvent>,
    pub last_export_path: Option<String>,
}

impl DebugLogger {
    pub fn new() -> Self {
        Self {
            active: None,
            last_completed: None,
            pending_events: Vec::new(),
            last_export_path: None,
        }
    }

    pub fn start_match(&mut self, difficulty: &str, player: &str, opponent: &str, opp_id: &str) {
        self.pending_events.clear();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        self.active = Some(MatchLog {
            id: format!("match_{ts}"),
            difficulty: difficulty.to_string(),
            player: player.to_string(),
            opponent: opponent.to_string(),
            opponent_id: opp_id.to_string(),
            total_frames: 0,
            event_frames: Vec::new(),
            result: None,
            frames: Vec::with_capacity(4096),
        });
    }

    pub fn log_event(&mut self, kind: &str, detail: impl Into<String>) {
        if self.active.is_some() {
            self.pending_events.push(LogEvent {
                kind: kind.to_string(),
                detail: detail.into(),
            });
        }
    }

    fn snap(f: &Fighter) -> FighterSnap {
        FighterSnap {
            x: f.x.round() as i32,
            vx: f.vx.round() as i32,
            hp: f.hp.round() as i32,
            st: f.stamina.round() as i32,
            sp: f.spirit.round() as i32,
            kd: f.knockdowns,
            st8: f.state.as_str(),
            mv: f.current_move.map(|m| m.key_str()),
            ph: f.move_phase.as_str(),
            mf: if f.state == FighterState::Attack {
                (f.move_timer * FPS).round().max(0.0) as i32
            } else {
                0
            },
            sf: if matches!(
                f.state,
                FighterState::Hitstun | FighterState::Blockstun | FighterState::Weave
            ) {
                (f.state_timer * FPS).round().max(0.0) as i32
            } else {
                0
            },
        }
    }

    pub fn record_frame(
        &mut self,
        time: f32,
        round: u32,
        round_timer: f32,
        player: &Fighter,
        opp: &Fighter,
        _ai: &RivalAI,
    ) {
        let Some(m) = &mut self.active else { return };
        let f_idx = m.frames.len();
        let ev = if self.pending_events.is_empty() {
            None
        } else {
            m.event_frames.push(f_idx);
            Some(std::mem::take(&mut self.pending_events))
        };
        m.frames.push(FrameLog {
            f: f_idx,
            t: (time * 1000.0).round() / 1000.0,
            r: round,
            rt: (round_timer.max(0.0) * 100.0).round() / 100.0,
            dist: (opp.x - player.x).abs().round() as i32,
            p: Self::snap(player),
            o: Self::snap(opp),
            ev,
        });
        m.total_frames = m.frames.len();
    }

    pub fn end_match(&mut self, result: MatchResultLog) {
        if let Some(mut m) = self.active.take() {
            m.result = Some(result);
            self.last_completed = Some(m);
        }
    }

    #[allow(dead_code)]
    pub fn export_latest(&mut self) -> Option<String> {
        let target = self.last_completed.as_ref().or(self.active.as_ref())?;
        let base_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let logs_dir = base_dir.join("logs");
        let _ = fs::create_dir_all(&logs_dir);
        let path = logs_dir.join(format!("ippo-match-{}-{}.json", target.opponent_id, target.id));
        if let Ok(text) = serde_json::to_string_pretty(target) {
            if fs::write(&path, text).is_ok() {
                let s = path.to_string_lossy().to_string();
                self.last_export_path = Some(s.clone());
                return Some(s);
            }
        }
        None
    }
}
