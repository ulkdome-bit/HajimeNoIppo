use crate::data::{fighter_config_by_id, FighterId, FRAME};
use crate::fighter::{step_fighter, CombatEvent, Fighter, FighterInput, FighterState, MovePhase};

#[derive(Clone, Debug)]
pub struct SimDownState {
    pub active: bool,
    pub p1_is_down: bool,
    pub count: u32,
    pub count_frames: i32,
}

#[derive(Clone, Debug)]
pub enum SimEvent {
    Combat(CombatEvent),
    Bell(u32),
    Banner { text: String, is_gold: bool, duration: f32 },
    BoutEnd { p1_won: bool, reason: &'static str },
}

/// 100% deterministic, cheaply cloneable gameplay state for GGPO Rollback Netcode
/// and Local 2P Versus. Zero `get_time()`, zero RNG, integer frame counters!
#[derive(Clone)]
pub struct SimState {
    pub frame: u32,
    pub p1: Fighter,
    pub p2: Fighter,
    pub round: u32,
    pub round_frames: i32,
    pub hitstop_frames: i32,
    pub resume_frames: i32,
    pub down: SimDownState,
    pub bout_over: Option<(bool, &'static str)>,
}

impl SimState {
    pub fn new(p1_id: FighterId, p2_id: FighterId) -> Self {
        let p1_cfg = fighter_config_by_id(p1_id, true);
        let p2_cfg = fighter_config_by_id(p2_id, true); // Symmetric playable HP/Stamina in PvP!
        Self {
            frame: 0,
            p1: Fighter::new(p1_cfg, 340.0, 1.0, true),
            p2: Fighter::new(p2_cfg, 760.0, -1.0, false),
            round: 1,
            round_frames: 45 * 60,
            hitstop_frames: 0,
            resume_frames: 0,
            down: SimDownState {
                active: false,
                p1_is_down: false,
                count: 0,
                count_frames: 0,
            },
            bout_over: None,
        }
    }

    /// Fast deterministic FNV-1a checksum for rollback desync detection!
    pub fn checksum(&self) -> u32 {
        let mut h: u32 = 2166136261;
        let mut mix = |v: u32| {
            h ^= v;
            h = h.wrapping_mul(16777619);
        };
        mix(self.frame);
        mix(self.round);
        mix(self.round_frames as u32);
        mix(self.hitstop_frames as u32);
        mix(self.resume_frames as u32);
        mix(self.down.active as u32);
        mix(self.down.count);
        for f in [&self.p1, &self.p2] {
            mix(f.x.to_bits());
            mix(f.vx.to_bits());
            mix(f.hp.to_bits());
            mix(f.stamina.to_bits());
            mix(f.spirit.to_bits());
            mix(f.state as u32);
            mix(f.move_phase as u32);
            mix(f.knockdowns);
            mix(f.guard_low as u32);
        }
        h
    }

    fn rise_from_down(&mut self, out: &mut Vec<SimEvent>) {
        let p1_down = self.down.p1_is_down;
        self.down.active = false;
        {
            let f = if p1_down { &mut self.p1 } else { &mut self.p2 };
            f.state = FighterState::Idle;
            let hp_ratio = if f.knockdowns == 1 { 0.58 } else { 0.38 };
            f.hp = (f.max_hp * hp_ratio).round();
            f.hp_trail = f.hp;
            f.hp_trail_delay = 0.0;
            f.stamina = f.max_stamina * 0.7;
            f.invuln_timer = 0.5;
        }
        self.p1.x = 390.0;
        self.p1.vx = 0.0;
        self.p1.facing = 1.0;
        self.p1.state = FighterState::Idle;
        self.p1.current_move = None;
        self.p1.move_phase = MovePhase::None;

        self.p2.x = 710.0;
        self.p2.vx = 0.0;
        self.p2.facing = -1.0;
        self.p2.state = FighterState::Idle;
        self.p2.current_move = None;
        self.p2.move_phase = MovePhase::None;

        self.resume_frames = 69; // 1.15s GET READY... -> BOX!!
        out.push(SimEvent::Banner {
            text: "GET READY...".to_string(),
            is_gold: true,
            duration: 0.9,
        });
    }

    /// Advance exactly 1 deterministic 60Hz frame from packed 2-byte inputs!
    pub fn step(&mut self, p1_bits: u16, p2_bits: u16) -> Vec<SimEvent> {
        let mut out = Vec::new();
        self.frame = self.frame.wrapping_add(1);

        if self.bout_over.is_some() {
            return out;
        }

        if self.hitstop_frames > 0 {
            self.hitstop_frames -= 1;
            return out;
        }

        if self.resume_frames > 0 {
            self.resume_frames -= 1;
            self.p1.anim_time += FRAME;
            self.p2.anim_time += FRAME;
            if self.resume_frames == 0 {
                out.push(SimEvent::Bell(1));
                out.push(SimEvent::Banner {
                    text: "BOX!!".to_string(),
                    is_gold: false,
                    duration: 0.55,
                });
            }
            return out;
        }

        let (p1_inp, p1_mash) = FighterInput::from_net_bits(p1_bits, self.p1.config.id);
        let (p2_inp, p2_mash) = FighterInput::from_net_bits(p2_bits, self.p2.config.id);

        if self.down.active {
            let mut c1 = (false, false, false);
            let mut c2 = (false, false, false);
            let mut cevs = Vec::new();
            step_fighter(&mut self.p1, &mut self.p2, FRAME, None, &mut c1, &mut cevs);
            step_fighter(&mut self.p2, &mut self.p1, FRAME, None, &mut c2, &mut cevs);

            let (downed, mashed) = if self.down.p1_is_down {
                (&mut self.p1, p1_mash)
            } else {
                (&mut self.p2, p2_mash)
            };
            if mashed && downed.knockdowns < 3 {
                let inc = if downed.knockdowns == 1 { 18.0 } else { 12.0 };
                downed.down_recover_progress = (downed.down_recover_progress + inc).min(100.0);
                if downed.down_recover_progress >= 100.0 {
                    self.rise_from_down(&mut out);
                    return out;
                }
            }
            downed.down_recover_progress = (downed.down_recover_progress - 9.0 * FRAME).max(0.0);

            self.down.count_frames -= 1;
            if self.down.count_frames <= 0 {
                self.down.count += 1;
                self.down.count_frames = 51; // 0.85s per count
                if self.down.count >= 10 {
                    let p1_won = !self.down.p1_is_down;
                    self.down.active = false;
                    self.bout_over = Some((p1_won, "KNOCKOUT (10-COUNT)"));
                    out.push(SimEvent::BoutEnd { p1_won, reason: "KNOCKOUT (10-COUNT)" });
                }
            }
            return out;
        }

        let mut c1 = (false, false, false);
        let mut c2 = (false, false, false);
        let mut cevs = Vec::new();
        step_fighter(&mut self.p1, &mut self.p2, FRAME, Some(p1_inp), &mut c1, &mut cevs);
        step_fighter(&mut self.p2, &mut self.p1, FRAME, Some(p2_inp), &mut c2, &mut cevs);

        for ev in cevs {
            match &ev {
                CombatEvent::Hit { mv, is_counter, is_punish, .. } => {
                    let hs = crate::data::get_move(*mv).hitstop_f
                        + if *is_counter { 4 } else if *is_punish { 2 } else { 0 };
                    self.hitstop_frames = self.hitstop_frames.max(hs);
                }
                CombatEvent::Block { mv, .. } => {
                    let bs = crate::data::get_move(*mv).blockstop_f;
                    self.hitstop_frames = self.hitstop_frames.max(bs);
                }
                CombatEvent::GuardCrush { .. } => {
                    self.hitstop_frames = self.hitstop_frames.max(10);
                }
                CombatEvent::Armored { .. } => {
                    self.hitstop_frames = self.hitstop_frames.max(3);
                }
                CombatEvent::Down { fighter_is_player, knockdowns, .. } => {
                    self.hitstop_frames = self.hitstop_frames.max(12);
                    if *knockdowns >= 3 {
                        let p1_won = !fighter_is_player;
                        self.bout_over = Some((p1_won, "3-KNOCKDOWN TKO"));
                        out.push(SimEvent::BoutEnd { p1_won, reason: "3-KNOCKDOWN TKO" });
                    } else {
                        self.down.active = true;
                        self.down.p1_is_down = *fighter_is_player;
                        self.down.count = 0;
                        self.down.count_frames = 54;
                    }
                }
                _ => {}
            }
            out.push(SimEvent::Combat(ev));
        }

        self.round_frames -= 1;
        if self.round_frames <= 0 && self.bout_over.is_none() {
            if self.round < 3 {
                self.round += 1;
                self.round_frames = 45 * 60;
                self.p1.reset_for_round(340.0, 1.0);
                self.p2.reset_for_round(760.0, -1.0);
                out.push(SimEvent::Bell(2));
                out.push(SimEvent::Banner {
                    text: format!("ROUND {} - FIGHT!", self.round),
                    is_gold: true,
                    duration: 1.25,
                });
            } else {
                let p1_score = self.p1.hp / self.p1.max_hp - self.p1.knockdowns as f32 * 0.2;
                let p2_score = self.p2.hp / self.p2.max_hp - self.p2.knockdowns as f32 * 0.2;
                let p1_won = p1_score >= p2_score;
                self.bout_over = Some((p1_won, "JUDGES' DECISION"));
                out.push(SimEvent::BoutEnd { p1_won, reason: "JUDGES' DECISION" });
            }
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::MoveId;

    #[test]
    fn sim_is_bit_for_bit_deterministic_and_rollback_safe() {
        let mut a = SimState::new(FighterId::Ippo, FighterId::Mashiba);
        let mut b = SimState::new(FighterId::Ippo, FighterId::Mashiba);

        let mut p1_stream = Vec::new();
        let mut p2_stream = Vec::new();
        for f in 0..300u32 {
            let p1 = FighterInput {
                move_x: if f < 30 { 1 } else { 0 },
                down: (f / 20) % 2 == 1,
                guard: f % 50 > 35,
                weave: f == 60,
                attack: match f {
                    40 => Some(MoveId::Jab),
                    48 => Some(MoveId::Liver),
                    90 => Some(MoveId::Clinch),
                    _ => None,
                },
                dempsey: false,
            };
            let p2 = FighterInput {
                move_x: if f < 25 { -1 } else { 0 },
                down: false,
                guard: f >= 35 && f <= 95,
                weave: false,
                attack: if f == 120 { Some(MoveId::FlickerJab) } else { None },
                dempsey: false,
            };
            p1_stream.push(p1.to_net_bits(FighterId::Ippo, false));
            p2_stream.push(p2.to_net_bits(FighterId::Mashiba, false));
        }

        // Run A straight through
        let mut a_hashes = Vec::new();
        for f in 0..300 {
            let _ = a.step(p1_stream[f], p2_stream[f]);
            a_hashes.push(a.checksum());
        }

        // Run B with a simulated 6-frame misprediction + rollback at frame 85!
        let mut snap80 = None;
        for f in 0..300 {
            if f == 80 {
                snap80 = Some(b.clone());
            }
            if (80..86).contains(&f) {
                // Deliberately wrong remote input (predicted neutral)
                let _ = b.step(p1_stream[f], 0);
                if f == 85 {
                    // Rollback to 80 and resimulate 80..=85 with real inputs!
                    b = snap80.clone().unwrap();
                    for rf in 80..=85 {
                        let _ = b.step(p1_stream[rf], p2_stream[rf]);
                    }
                }
            } else {
                let _ = b.step(p1_stream[f], p2_stream[f]);
            }
            if f >= 85 || f < 80 {
                assert_eq!(a_hashes[f], b.checksum(), "Checksum mismatch at frame {f}");
            }
        }
    }

    fn bits(fid: FighterId, inp: FighterInput) -> u16 {
        inp.to_net_bits(fid, false)
    }

    #[test]
    fn super_weave_passes_through_and_swaps_sides() {
        let mut s = SimState::new(FighterId::Ippo, FighterId::Miyata);
        s.p1.x = 300.0;
        s.p2.x = 385.0;
        let weave_fwd = bits(FighterId::Ippo, FighterInput { move_x: 1, weave: true, ..Default::default() });
        let neutral = 0u16;

        // Frame 0: start forward weave; Frame 8 (~0.13s): chain into Super Weave!
        for f in 0..45 {
            let p1b = if f == 0 || f == 8 { weave_fwd } else { neutral };
            let _ = s.step(p1b, neutral);
        }
        assert!(
            s.p1.x > s.p2.x,
            "Expected P1 to pass through and swap sides (p1.x={}, p2.x={})",
            s.p1.x,
            s.p2.x
        );
    }

    #[test]
    fn grab_counters_super_weave_throws_to_origin_and_stuns_3s() {
        let mut s = SimState::new(FighterId::Ippo, FighterId::Miyata);
        s.p1.x = 140.0; // Cornered near RING_LEFT
        s.p2.x = 230.0;
        let weave_fwd = bits(FighterId::Ippo, FighterInput { move_x: 1, weave: true, ..Default::default() });
        let clinch = bits(FighterId::Miyata, FighterInput { attack: Some(MoveId::Clinch), ..Default::default() });
        let neutral = 0u16;

        let mut caught = false;
        for f in 0..40 {
            let p1b = if f == 0 || f == 8 { weave_fwd } else { neutral };
            let p2b = if f == 10 { clinch } else { neutral };
            let evs = s.step(p1b, p2b);
            if evs.iter().any(|e| matches!(e, SimEvent::Combat(CombatEvent::PivotCrush { .. }))) {
                caught = true;
            }
        }
        assert!(caught, "Expected Clinch to catch Super Weave with PivotCrush");
        assert!(s.p1.dizzy_stunned, "Expected P1 to be dizzy stunned");
        assert!(s.p1.state == FighterState::Hitstun && s.p1.state_timer > 2.0, "Expected ~3s dizzy stun");
        assert!(s.p1.x < s.p2.x, "Expected P1 thrown back to left corner origin side (p1={}, p2={})", s.p1.x, s.p2.x);
    }

    #[test]
    fn clinch_beats_normal_weave_and_guard() {
        let mut s = SimState::new(FighterId::Ippo, FighterId::Miyata);
        s.p1.x = 400.0;
        s.p2.x = 480.0;
        let clinch = bits(FighterId::Ippo, FighterInput { attack: Some(MoveId::Clinch), ..Default::default() });
        let weave = bits(FighterId::Miyata, FighterInput { move_x: -1, weave: true, ..Default::default() });
        let mut hit = false;
        for f in 0..20 {
            let p1b = if f == 0 { clinch } else { 0 };
            let p2b = if f == 4 { weave } else { 0 };
            let evs = s.step(p1b, p2b);
            if evs.iter().any(|e| matches!(e, SimEvent::Combat(CombatEvent::Hit { is_player_atk: true, mv: MoveId::Clinch, .. }))) {
                hit = true;
            }
        }
        assert!(hit, "Expected Clinch to beat Normal Weave at normal clinch range");
    }

    #[test]
    fn two_hit_light_hit_confirm_chain_works() {
        let mut s = SimState::new(FighterId::Ippo, FighterId::Miyata);
        s.p1.x = 400.0;
        s.p2.x = 485.0;
        let jab = bits(FighterId::Ippo, FighterInput { attack: Some(MoveId::Jab), ..Default::default() });
        let body_jab = bits(FighterId::Ippo, FighterInput { down: true, attack: Some(MoveId::BodyJab), ..Default::default() });
        let mut hits = 0u32;
        for f in 0..40 {
            let p1b = if f == 0 { jab } else if f == 14 { body_jab } else { 0 };
            let evs = s.step(p1b, 0);
            for e in evs {
                if matches!(e, SimEvent::Combat(CombatEvent::Hit { is_player_atk: true, .. })) {
                    hits += 1;
                }
            }
        }
        assert_eq!(hits, 2, "Expected Jab -> BodyJab 2-hit light hit-confirm chain to land 2 hits");
    }

    #[test]
    fn dizzy_stun_ends_on_first_hit_with_unscaled_combo() {
        let mut s = SimState::new(FighterId::Ippo, FighterId::Miyata);
        s.p1.x = 400.0;
        s.p2.x = 480.0;
        s.p2.state = FighterState::Hitstun;
        s.p2.state_timer = 3.0;
        s.p2.dizzy_stunned = true;
        s.p2.combo_taken = 0;

        let liver = bits(FighterId::Ippo, FighterInput { attack: Some(MoveId::Liver), ..Default::default() });
        let mut landed = false;
        for f in 0..20 {
            let p1b = if f == 0 { liver } else { 0 };
            let evs = s.step(p1b, 0);
            if evs.iter().any(|e| matches!(e, SimEvent::Combat(CombatEvent::Hit { is_player_atk: true, combo: 1, .. }))) {
                landed = true;
            }
        }
        assert!(landed, "Expected first hit on dizzy opponent to start a fresh combo=1");
        assert!(!s.p2.dizzy_stunned, "Expected dizzy_stunned to clear on first hit");
        assert!(s.p2.state_timer < 1.0, "Expected 3s dizzy stun to be replaced by normal hitstun");
    }
}
