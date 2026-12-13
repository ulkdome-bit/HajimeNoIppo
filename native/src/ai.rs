use crate::data::{get_move, AiProfile, FighterId, MoveHeight, MoveId, FPS, RING_LEFT, RING_RIGHT};
use crate::fighter::{ConnectResult, Fighter, FighterInput, FighterState, MovePhase};
use macroquad::rand::gen_range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Normal,
    Hard,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Difficulty::Normal => "normal",
            Difficulty::Hard => "hard",
        }
    }
}

pub struct RivalAI {
    pub fighter_id: FighterId,
    pub profile: AiProfile,
    pub is_hard: bool,

    think_timer: f32,
    desired_move_x: i8,
    guard_timer: f32,
    guard_low_choice: bool,
    retreat_timer: f32,
    burst_count: u32,
    pub queued_follow_up: Option<MoveId>,
    queued_weave: bool,
    post_weave_punish: bool,
    planned_feint: bool,
    planned_super_weave: bool,
    reacted_to_super_weave: bool,
    in_spirit_step_combo: bool,
    spirit_step_used: bool,

    last_player_move: Option<MoveId>,
    last_tracked_instance: Option<MoveId>,
    pub player_repeat_count: u32,
    pub player_guard_duration: f32,
    reacted_to_current: bool,
    attack_visible_timer: f32,
}

impl RivalAI {
    pub fn new(fighter_id: FighterId, profile: AiProfile, diff: Difficulty) -> Self {
        Self {
            fighter_id,
            profile,
            is_hard: diff == Difficulty::Hard,
            think_timer: 0.22,
            desired_move_x: 0,
            guard_timer: 0.0,
            guard_low_choice: false,
            retreat_timer: 0.0,
            burst_count: 0,
            queued_follow_up: None,
            queued_weave: false,
            post_weave_punish: false,
            planned_feint: false,
            planned_super_weave: false,
            reacted_to_super_weave: false,
            in_spirit_step_combo: false,
            spirit_step_used: false,
            last_player_move: None,
            last_tracked_instance: None,
            player_repeat_count: 0,
            player_guard_duration: 0.0,
            reacted_to_current: false,
            attack_visible_timer: 0.0,
        }
    }

    fn scale_chance(&self, base: f32) -> f32 {
        if !self.is_hard {
            base
        } else {
            (base * 1.24 + 0.06).min(0.84)
        }
    }

    fn reaction_delay(&self) -> f32 {
        let mult = if self.is_hard { 0.68 } else { 1.0 };
        gen_range(self.profile.reaction_min, self.profile.reaction_max) * mult
    }

    fn rand01() -> f32 {
        gen_range(0.0_f32, 1.0_f32)
    }

    fn track_habits(&mut self, dt: f32, player: &Fighter) {
        if player.is_guarding() {
            self.player_guard_duration += dt;
        } else {
            self.player_guard_duration = (self.player_guard_duration - dt * 2.0).max(0.0);
        }

        if player.state == FighterState::Attack && player.move_phase == MovePhase::Startup {
            self.attack_visible_timer += dt;
            if player.current_move != self.last_tracked_instance {
                self.last_tracked_instance = player.current_move;
                self.reacted_to_current = false;
                self.attack_visible_timer = dt;
                if player.current_move == self.last_player_move {
                    self.player_repeat_count += 1;
                } else {
                    self.last_player_move = player.current_move;
                    self.player_repeat_count = 1;
                }
            }
        } else if player.state != FighterState::Attack {
            self.last_tracked_instance = None;
            self.reacted_to_current = false;
            self.attack_visible_timer = 0.0;
        }
    }

    fn pick_interrupt_move(&self, me: &Fighter, dist: f32, p_rem_startup_f: i32) -> Option<MoveId> {
        if me.stamina < 12.0 {
            return None;
        }
        let flicker = get_move(MoveId::FlickerJab);
        if self.fighter_id == FighterId::Mashiba
            && dist <= flicker.range
            && flicker.startup_f < p_rem_startup_f
        {
            return Some(MoveId::FlickerJab);
        }
        let jab = get_move(MoveId::Jab);
        if dist <= jab.range && jab.startup_f < p_rem_startup_f {
            return Some(MoveId::Jab);
        }
        None
    }

    fn pick_punish_move(&self, me: &Fighter, dist: f32, p_rem_rec_f: i32) -> Option<MoveId> {
        if me.stamina < 14.0 {
            return None;
        }
        let spec = get_move(self.profile.special_move);
        if me.stamina >= spec.stamina_cost && dist <= spec.range && spec.startup_f <= p_rem_rec_f + 2 {
            return Some(self.profile.special_move);
        }
        let med_id = self.fighter_id.med_move();
        let med = get_move(med_id);
        if me.stamina >= med.stamina_cost && dist <= med.range && med.startup_f <= p_rem_rec_f + 1 {
            return Some(med_id);
        }
        let flicker = get_move(MoveId::FlickerJab);
        if self.fighter_id == FighterId::Mashiba
            && dist <= flicker.range
            && flicker.startup_f <= p_rem_rec_f + 1
        {
            return Some(MoveId::FlickerJab);
        }
        let jab = get_move(MoveId::Jab);
        if dist <= jab.range && jab.startup_f <= p_rem_rec_f + 1 {
            return Some(MoveId::Jab);
        }
        None
    }

    pub fn get_input(&mut self, dt: f32, me: &Fighter, player: &Fighter) -> FighterInput {
        let mut inp = FighterInput::default();
        if me.state == FighterState::Down || player.state == FighterState::Down {
            self.queued_follow_up = None;
            self.queued_weave = false;
            self.burst_count = 0;
            self.post_weave_punish = false;
            self.planned_feint = false;
            self.planned_super_weave = false;
            self.reacted_to_super_weave = false;
            self.in_spirit_step_combo = false;
            self.spirit_step_used = false;
            self.guard_timer = 0.0;
            self.retreat_timer = 0.0;
            return inp;
        }
        if player.state != FighterState::Hitstun && me.state != FighterState::Weave {
            self.spirit_step_used = false;
            self.in_spirit_step_combo = false;
        }

        self.track_habits(dt, player);

        let dist = (player.x - me.x).abs();
        let dir_to_p: i8 = if player.x >= me.x { 1 } else { -1 };
        let player_approaching = player.vx * (dir_to_p as f32) < -40.0;
        let near_wall = (dir_to_p > 0 && me.x < RING_LEFT + 125.0)
            || (dir_to_p < 0 && me.x > RING_RIGHT - 125.0);

        // 0. Execute planned Boxing Feint (Guard during frames 3..=6 of Medium/Heavy startup!)
        if self.planned_feint && me.state == FighterState::Attack && me.move_phase == MovePhase::Startup {
            if let Some(cur) = me.current_move {
                let mv = get_move(cur);
                let elapsed = mv.startup() - me.move_timer;
                if elapsed >= 3.0 * (1.0 / FPS) && elapsed <= 6.5 * (1.0 / FPS) && me.stamina >= 6.0 {
                    self.planned_feint = false;
                    self.think_timer = 0.06;
                    inp.guard = true;
                    return inp;
                }
            }
        } else if me.state != FighterState::Attack {
            self.planned_feint = false;
        }

        if !(player.state == FighterState::Weave && player.weave_is_pivot) {
            self.reacted_to_super_weave = false;
        }
        if me.state != FighterState::Weave {
            self.planned_super_weave = false;
        }

        // 0a. Chain forward weave into SUPER WEAVE to escape the corner & swap sides!
        if me.state == FighterState::Weave
            && !me.weave_is_pivot
            && me.weave_elapsed >= 0.105
            && me.stamina >= 20.0
            && (me.weave_dir * (dir_to_p as f32) > 0.0)
        {
            if self.planned_super_weave {
                self.planned_super_weave = false;
                inp.weave = true;
                return inp;
            }
            if near_wall && dist <= 165.0 && Self::rand01() < if self.is_hard { 0.45 } else { 0.18 } {
                inp.weave = true;
                return inp;
            }
        }

        // 0b. Immediate follow-up out of Spirit Step weave-cancel!
        if self.in_spirit_step_combo && me.can_cancel_from_weave() {
            self.in_spirit_step_combo = false;
            let next_mv = match self.fighter_id {
                FighterId::Ippo => MoveId::Liver,
                FighterId::Miyata => MoveId::BodyCounter,
                FighterId::Mashiba => MoveId::WhipUpper,
                FighterId::Sendo => MoveId::TigerBody,
                FighterId::Volg => MoveId::WolfUpper,
                FighterId::Takamura => MoveId::HawkBody,
            };
            let mv = get_move(next_mv);
            if me.stamina >= mv.stamina_cost && dist <= mv.range + 28.0 {
                inp.attack = Some(next_mv);
                return inp;
            }
            let light = self.fighter_id.light_move();
            if me.stamina >= get_move(light).stamina_cost {
                inp.attack = Some(light);
                return inp;
            }
        }

        // 1. Dynamic Optimal Combo & Asymmetric Block-Pressure Engine!
        if me.state == FighterState::Attack && me.connect_result != ConnectResult::None {
            if let Some(cur) = me.current_move {
                // 1a. Block-pressure asymmetric strings (Mashiba 3x High/Low Flicker, Volg White Fang Trap & Reverse-Beat)
                if me.connect_result == ConnectResult::Block {
                    if self.fighter_id == FighterId::Mashiba
                        && matches!(cur, MoveId::FlickerJab | MoveId::LowFlicker)
                        && me.flicker_chain < 3
                        && me.stamina >= 16.0
                        && Self::rand01() < if self.is_hard { 0.80 } else { 0.45 }
                    {
                        let next_fl = if cur == MoveId::FlickerJab && Self::rand01() < 0.55 {
                            MoveId::LowFlicker
                        } else {
                            MoveId::FlickerJab
                        };
                        if me.can_cancel_into(next_fl) {
                            inp.attack = Some(next_fl);
                            return inp;
                        }
                    }
                    if self.fighter_id == FighterId::Volg && me.stamina >= 22.0 {
                        if cur == MoveId::WolfUpper
                            && me.can_cancel_into(MoveId::WhiteFang)
                            && Self::rand01() < if self.is_hard { 0.72 } else { 0.38 }
                        {
                            inp.attack = Some(MoveId::WhiteFang);
                            return inp;
                        }
                        if cur == MoveId::WhiteFang
                            && me.can_cancel_into(MoveId::BodyJab)
                            && Self::rand01() < if self.is_hard { 0.68 } else { 0.30 }
                        {
                            inp.attack = Some(MoveId::BodyJab);
                            return inp;
                        }
                    }
                }

                // 1b. Hit-confirm Optimal Combo Engine (Hard AI executes full Trial-2 optimal cashouts!)
                if me.connect_result == ConnectResult::Hit {
                    let ext_chance = if self.is_hard { 0.90 } else { 0.52 };
                    let super_mv = self.fighter_id.super_move();
                    let med_mv = self.fighter_id.med_move();
                    let hvy_mv = self.fighter_id.heavy_move();

                    // Priority 1: Cash out 100% Spirit Super after Heavy/Medium (or once Spirit Step is spent)!
                    if me.spirit >= 100.0
                        && me.can_cancel_into(super_mv)
                        && (self.spirit_step_used || cur == hvy_mv || player.hp <= 46.0)
                        && Self::rand01() < if self.is_hard { 0.92 } else { 0.60 }
                    {
                        inp.dempsey = true;
                        self.queued_follow_up = None;
                        return inp;
                    }

                    // Priority 2: Character-exclusive Asymmetric Reverse-Cancels & Rope-Bounce Links!
                    let asym_next = match (self.fighter_id, cur) {
                        (FighterId::Takamura, MoveId::Clinch) => Some(MoveId::HawkBody),
                        (FighterId::Ippo, MoveId::Gazelle) if !me.reverse_cancel_used => Some(MoveId::Liver),
                        (FighterId::Miyata, MoveId::JoltCounter) if !me.reverse_cancel_used => Some(MoveId::BodyCounter),
                        (FighterId::Sendo, MoveId::Smash) if me.last_hit_rope_bounced && !me.reverse_cancel_used => Some(MoveId::TigerBody),
                        (FighterId::Volg, MoveId::WhiteFang) if !me.reverse_cancel_used => Some(MoveId::BodyJab),
                        _ => None,
                    };
                    if let Some(next_mv) = asym_next {
                        let nd = get_move(next_mv);
                        if me.can_cancel_into(next_mv)
                            && me.stamina >= nd.stamina_cost
                            && Self::rand01() < if self.is_hard { 0.88 } else { 0.45 }
                        {
                            inp.attack = Some(next_mv);
                            self.queued_follow_up = None;
                            return inp;
                        }
                    }

                    // Priority 3: Spirit Step Cancel (-25% Spirit) off connected Heavy to extend into optimal cashout!
                    let want_spirit_step = cur == hvy_mv
                        && !self.spirit_step_used
                        && me.spirit >= 25.0
                        && me.can_cancel_weave()
                        && me.stamina >= 28.0
                        && Self::rand01() < if self.is_hard { 0.84 } else { 0.30 };
                    if want_spirit_step {
                        inp.weave = true;
                        inp.move_x = dir_to_p;
                        self.in_spirit_step_combo = true;
                        self.spirit_step_used = true;
                        self.queued_follow_up = None;
                        return inp;
                    }

                    // Priority 4: Natural Escalation (Light -> Med/Speed-Skip, Flicker chain, Med -> Heavy)
                    let next_opt = match (self.fighter_id, cur) {
                        (FighterId::Miyata, MoveId::Jab) if self.is_hard && me.stamina >= 20.0 => Some(MoveId::JoltCounter),
                        (FighterId::Mashiba, MoveId::FlickerJab) if me.flicker_chain < 2 => Some(MoveId::LowFlicker),
                        (FighterId::Mashiba, MoveId::LowFlicker) if me.flicker_chain < 3 => Some(MoveId::FlickerJab),
                        (FighterId::Mashiba, MoveId::FlickerJab) => Some(MoveId::ChoppingRight),
                        (_, MoveId::Jab) if player.combo_taken <= 1 && Self::rand01() < 0.28 => {
                            Some(MoveId::BodyJab)
                        }
                        (_, MoveId::Jab | MoveId::BodyJab) => Some(med_mv),
                        (_, m) if m == med_mv => Some(hvy_mv),
                        _ => None,
                    };
                    if let Some(next_mv) = next_opt {
                        let nd = get_move(next_mv);
                        if me.can_cancel_into(next_mv)
                            && me.stamina >= nd.stamina_cost
                            && Self::rand01() < ext_chance
                        {
                            inp.attack = Some(next_mv);
                            self.queued_follow_up = None;
                            return inp;
                        }
                    }
                }
            }

            if self.queued_weave && me.can_cancel_weave() && !near_wall {
                inp.weave = true;
                inp.move_x = -dir_to_p;
                self.queued_weave = false;
                return inp;
            }
            if let Some(next_mv) = self.queued_follow_up {
                if me.can_cancel_into(next_mv) {
                    inp.attack = Some(next_mv);
                    self.queued_follow_up = None;
                    return inp;
                }
            }
        }

        // 1b. Guard Crush & Dizzy Stun Capitalize! Never let a shattered guard or 3s stun go unpunished.
        if (player.guard_crushed || player.dizzy_stunned) && player.state == FighterState::Hitstun {
            self.guard_timer = 0.0;
            self.retreat_timer = 0.0;
            self.think_timer = 0.0;

            let spec_id = self.profile.special_move;
            let spec = get_move(spec_id);
            let med_id = self.fighter_id.med_move();
            let med = get_move(med_id);

            // Cancel straight out of the guard-breaking attack if possible
            if me.state == FighterState::Attack && me.connect_result == ConnectResult::Hit {
                if me.can_cancel_into(spec_id)
                    && dist <= spec.range + 14.0
                    && me.stamina >= spec.stamina_cost
                {
                    inp.attack = Some(spec_id);
                    self.queued_follow_up = None;
                    return inp;
                }
                if me.can_cancel_into(med_id)
                    && dist <= med.range + 10.0
                    && me.stamina >= med.stamina_cost
                {
                    inp.attack = Some(med_id);
                    return inp;
                }
            }

            if me.can_act() {
                let rem_f = (player.state_timer * FPS).round() as i32;
                if dist <= spec.range
                    && me.stamina >= spec.stamina_cost
                    && spec.startup_f <= rem_f + 4
                {
                    inp.attack = Some(spec_id);
                    self.think_timer = self.reaction_delay() * 0.7;
                    return inp;
                }
                if dist <= med.range
                    && me.stamina >= med.stamina_cost
                    && med.startup_f <= rem_f + 2
                {
                    inp.attack = Some(med_id);
                    self.think_timer = self.reaction_delay() * 0.7;
                    return inp;
                }
                if self.fighter_id == FighterId::Mashiba {
                    let fl = get_move(MoveId::FlickerJab);
                    if dist <= fl.range && me.stamina >= fl.stamina_cost {
                        inp.attack = Some(MoveId::FlickerJab);
                        self.think_timer = self.reaction_delay() * 0.7;
                        return inp;
                    }
                }
                let jab = get_move(MoveId::Jab);
                if dist <= jab.range && me.stamina >= jab.stamina_cost {
                    inp.attack = Some(MoveId::Jab);
                    self.think_timer = self.reaction_delay() * 0.7;
                    return inp;
                }
                // Pushed slightly out of range — sprint forward immediately to cash out!
                inp.move_x = dir_to_p;
                return inp;
            }
        }

        // 1c. React to Player's Super Weave with Grab (Clinch) Giga-AOE Counter-Throw!
        if player.state == FighterState::Weave
            && player.weave_is_pivot
            && dist <= 220.0
            && me.can_act()
            && !self.reacted_to_super_weave
        {
            let sw_total = (player.config.weave_dur_f * 1.5).max(22.0) * (1.0 / FPS);
            if player.state_timer <= sw_total - 0.065 {
                self.reacted_to_super_weave = true;
                if me.stamina >= 12.0 && Self::rand01() < if self.is_hard { 0.62 } else { 0.28 } {
                    self.guard_timer = 0.0;
                    self.retreat_timer = 0.0;
                    inp.attack = Some(MoveId::Clinch);
                    self.think_timer = self.reaction_delay() * 0.6;
                    return inp;
                }
            }
        }

        // 1d. Proactive Corner Escape via Forward Weave -> Super Weave!
        if near_wall
            && me.can_act()
            && me.weave_cooldown <= 0.0
            && me.stamina >= 38.0
            && dist <= 155.0
            && self.think_timer <= 0.0
            && (player.state == FighterState::Attack || player_approaching)
            && Self::rand01() < if self.is_hard { 0.36 } else { 0.16 }
        {
            self.planned_super_weave = true;
            self.guard_timer = 0.0;
            inp.weave = true;
            inp.move_x = dir_to_p;
            self.think_timer = self.reaction_delay();
            return inp;
        }

        // 2. Post-weave counter (supports weave-cancel after a clean SLIP or on Hard!)
        let ai_can_weave_cancel = me.can_cancel_from_weave()
            && (me.weave_slipped || (self.is_hard && matches!(self.fighter_id, FighterId::Miyata | FighterId::Sendo | FighterId::Ippo)));
        if self.post_weave_punish && (me.can_act() || ai_can_weave_cancel) {
            self.post_weave_punish = false;
            let spec = get_move(self.profile.special_move);
            if dist <= spec.range + 16.0 && me.stamina >= spec.stamina_cost {
                inp.attack = Some(self.profile.special_move);
                self.think_timer = self.reaction_delay();
                return inp;
            }
            let med_id = self.fighter_id.med_move();
            let med = get_move(med_id);
            if dist <= med.range + 10.0 && me.stamina >= med.stamina_cost {
                inp.attack = Some(med_id);
                self.think_timer = self.reaction_delay();
                return inp;
            }
        }

        // 3. Active guard timer (with block-punish; Supers are blockable so hold High Guard against them!)
        if self.guard_timer > 0.0 {
            if player.state == FighterState::Attack
                && player.current_move.map(|m| m.is_super()).unwrap_or(false)
            {
                self.guard_low_choice = false; // Supers are Mid/Overhead — keep High Guard!
            }
            self.guard_timer -= dt;
            if player.state == FighterState::Attack
                && player.move_phase == MovePhase::Recovery
                && me.state != FighterState::Blockstun
            {
                let p_rem = (player.move_timer * FPS).round() as i32;
                if let Some(punish) = self.pick_punish_move(me, dist, p_rem) {
                    if Self::rand01() < if self.is_hard { 0.78 } else { 0.48 } {
                        self.guard_timer = 0.0;
                        inp.attack = Some(punish);
                        self.think_timer = self.reaction_delay();
                        return inp;
                    }
                }
            }
            if player.state != FighterState::Attack && dist > 145.0 {
                self.guard_timer = 0.0;
            } else {
                inp.guard = true;
                inp.down = self.guard_low_choice;
                return inp;
            }
        }

        if self.retreat_timer > 0.0 {
            self.retreat_timer -= dt;
            if near_wall {
                self.retreat_timer = 0.0;
            } else {
                inp.move_x = -dir_to_p;
                return inp;
            }
        }

        // 3b. Continuous Anti-Barrage Super Defense (Dempsey Roll / Reaper Barrage!)
        if player.state == FighterState::Attack
            && player.current_move.map(|m| m.is_barrage()).unwrap_or(false)
            && matches!(player.move_phase, MovePhase::Startup | MovePhase::Active)
        {
            self.guard_timer = 0.0;
            self.think_timer = (self.think_timer - dt).max(0.0);
            if me.can_act() {
                let dempsey_range = get_move(player.current_move.unwrap()).range;
                let jab = get_move(MoveId::Jab);
                let flicker = get_move(MoveId::FlickerJab);

                // Mashiba can snipe Dempsey from outside its 136px reach with Flicker Jab!
                if self.fighter_id == FighterId::Mashiba
                    && dist > dempsey_range - 4.0
                    && dist <= flicker.range
                    && me.stamina >= flicker.stamina_cost
                    && self.think_timer <= 0.0
                {
                    if Self::rand01() < if self.is_hard { 0.85 } else { 0.58 } {
                        inp.attack = Some(MoveId::FlickerJab);
                        self.think_timer = 0.16;
                        return inp;
                    }
                }

                // Inside or near Dempsey's danger zone: evade continuously or counter-interrupt!
                if dist <= dempsey_range + 30.0 {
                    // 1. Back-weave out of the hurricane whenever off cooldown and not cornered
                    if !near_wall
                        && me.weave_cooldown <= 0.0
                        && me.stamina >= 12.0
                        && dist <= dempsey_range + 16.0
                    {
                        inp.weave = true;
                        inp.move_x = -dir_to_p;
                        self.post_weave_punish = false;
                        self.retreat_timer = 0.16;
                        return inp;
                    }

                    // 2. Cornered or caught in-between swings: attempt a fast counter-stop!
                    let swing_window = player.move_phase == MovePhase::Startup
                        || player.dempsey_hit_timer >= 0.11;
                    if swing_window && self.think_timer <= 0.0 {
                        let counter_chance = if near_wall {
                            if self.is_hard { 0.82 } else { 0.55 }
                        } else if self.fighter_id == FighterId::Miyata {
                            if self.is_hard { 0.65 } else { 0.35 }
                        } else if self.fighter_id == FighterId::Sendo {
                            if self.is_hard { 0.60 } else { 0.35 }
                        } else {
                            if self.is_hard { 0.45 } else { 0.25 }
                        };

                        if Self::rand01() < counter_chance {
                            if self.fighter_id == FighterId::Mashiba
                                && dist <= flicker.range
                                && me.stamina >= flicker.stamina_cost
                            {
                                inp.attack = Some(MoveId::FlickerJab);
                                self.think_timer = 0.18;
                                return inp;
                            }
                            if dist <= jab.range && me.stamina >= jab.stamina_cost {
                                inp.attack = Some(MoveId::Jab);
                                self.think_timer = 0.16;
                                return inp;
                            }
                        }
                    }

                    // 3. Otherwise keep backpedaling out of the remaining swings!
                    if !near_wall {
                        inp.move_x = -dir_to_p;
                        return inp;
                    }
                } else {
                    // Safely outside Dempsey reach: hold distance (or Miyata/Mashiba punish near end)
                    if self.fighter_id == FighterId::Miyata
                        && dist <= get_move(MoveId::JoltCounter).range + 8.0
                        && player.move_timer <= 0.28
                        && me.stamina >= get_move(MoveId::JoltCounter).stamina_cost
                        && Self::rand01() < if self.is_hard { 0.72 } else { 0.42 }
                    {
                        inp.attack = Some(MoveId::JoltCounter);
                        self.think_timer = 0.25;
                        return inp;
                    }
                    if !near_wall && dist < dempsey_range + 55.0 {
                        inp.move_x = -dir_to_p;
                    }
                    return inp;
                }
            }
            return inp;
        }

        // 4. Reactive Defense, Whiff Punish & Human Reaction Gate
        if player.state == FighterState::Attack {
            if player.move_phase == MovePhase::Recovery && me.can_act() && !self.reacted_to_current {
                let p_rem = (player.move_timer * FPS).round() as i32;
                if let Some(punish) = self.pick_punish_move(me, dist, p_rem) {
                    self.reacted_to_current = true;
                    let chance = if self.fighter_id == FighterId::Miyata {
                        self.scale_chance(0.62)
                    } else {
                        self.scale_chance(0.46)
                    };
                    if Self::rand01() < chance {
                        inp.attack = Some(punish);
                        self.think_timer = self.reaction_delay();
                        return inp;
                    }
                }
            }

            let min_react = if self.is_hard { 0.11 } else { 0.15 };
            let can_react = self.attack_visible_timer >= min_react
                || (self.player_repeat_count >= 2 && self.attack_visible_timer >= 0.04);

            if player.move_phase == MovePhase::Startup
                && me.can_act()
                && dist < 156.0
                && !self.reacted_to_current
                && can_react
            {
                self.reacted_to_current = true;

                let p_rem_start = (player.move_timer * FPS).round() as i32;
                let interrupt = self.pick_interrupt_move(me, dist, p_rem_start);
                let spam_boost = if self.player_repeat_count >= 3 {
                    if self.is_hard { 0.14 } else { 0.08 }
                } else {
                    0.0
                };

                let w_guard = self.profile.guard_chance * if self.is_hard { 1.15 } else { 1.0 } + spam_boost;
                let w_weave = if me.weave_cooldown <= 0.0 {
                    self.profile.weave_chance * if self.is_hard { 1.15 } else { 1.0 } + spam_boost * 0.6
                } else {
                    0.0
                };
                let w_int = if interrupt.is_some() {
                    self.profile.counter_tendency * if self.is_hard { 1.1 } else { 0.9 }
                } else {
                    0.0
                };
                let w_miss = if self.is_hard { 0.16 } else { 0.32 };

                let r = Self::rand01() * (w_guard + w_weave + w_int + w_miss);
                if r < w_guard {
                    self.guard_timer = gen_range(0.22, 0.36);
                    let incoming_body = player
                        .current_move
                        .map(|m| get_move(m).height == MoveHeight::Body)
                        .unwrap_or(false);
                    let read_acc = if self.is_hard { 0.78 } else { 0.52 };
                    self.guard_low_choice = if Self::rand01() < read_acc {
                        incoming_body
                    } else {
                        !incoming_body
                    };
                    inp.guard = true;
                    inp.down = self.guard_low_choice;
                    self.think_timer = 0.18;
                    return inp;
                } else if r < w_guard + w_weave {
                    inp.weave = true;
                    inp.move_x = if near_wall || self.fighter_id == FighterId::Sendo {
                        dir_to_p
                    } else {
                        -dir_to_p
                    };
                    self.post_weave_punish = Self::rand01() < if self.is_hard { 0.72 } else { 0.45 };
                    self.think_timer = self.reaction_delay() * 0.85;
                    return inp;
                } else if r < w_guard + w_weave + w_int {
                    if let Some(imv) = interrupt {
                        inp.attack = Some(imv);
                        if imv == MoveId::Jab && Self::rand01() < self.scale_chance(0.55) {
                            self.queued_follow_up = Some(MoveId::Liver);
                        }
                        self.think_timer = self.reaction_delay();
                        return inp;
                    }
                }
            }
        }

        // 5. Boss-specific neutral & corner strategy
        self.think_timer -= dt;
        if self.think_timer > 0.0 {
            if near_wall && self.desired_move_x == -dir_to_p {
                self.desired_move_x = 0;
            }
            inp.move_x = self.desired_move_x;
            return inp;
        }
        self.think_timer = self.reaction_delay();

        let low_st = if self.fighter_id == FighterId::Sendo { 16.0 } else { 24.0 };
        if me.stamina < low_st {
            if !near_wall && self.fighter_id != FighterId::Sendo {
                self.retreat_timer = 0.32;
                self.desired_move_x = -dir_to_p;
                inp.move_x = self.desired_move_x;
            } else {
                self.guard_timer = 0.26;
                inp.guard = true;
            }
            return inp;
        }

        // Anti-turtle Clinch Break when player holds guard up close (Takamura loves Clinch-starters!)
        let clinch_thresh = if self.fighter_id == FighterId::Takamura { 0.40 } else { 0.65 };
        let clinch_chance = if self.fighter_id == FighterId::Takamura {
            if self.is_hard { 0.72 } else { 0.45 }
        } else if self.is_hard {
            0.55
        } else {
            0.32
        };
        if self.player_guard_duration > clinch_thresh && dist <= 86.0 && me.stamina >= 16.0 {
            if Self::rand01() < clinch_chance {
                inp.attack = Some(MoveId::Clinch);
                self.think_timer = self.reaction_delay();
                return inp;
            }
        }

        // Unleash 100% Spirit Super when in clean range (or wait for combo confirm on Hard!)
        if me.spirit >= 100.0 && me.can_act() {
            let sup = get_move(self.fighter_id.super_move());
            if dist <= sup.range - 6.0 && Self::rand01() < if self.is_hard { 0.35 } else { 0.45 } {
                inp.dempsey = true;
                self.think_timer = self.reaction_delay();
                return inp;
            }
        }

        let out = match self.fighter_id {
            FighterId::Miyata => self.think_miyata(me, player, dist, dir_to_p, player_approaching, near_wall, inp),
            FighterId::Mashiba => self.think_mashiba(me, player, dist, dir_to_p, player_approaching, near_wall, inp),
            FighterId::Sendo => self.think_sendo(me, player, dist, dir_to_p, inp),
            FighterId::Ippo => self.think_ippo(me, player, dist, dir_to_p, inp),
            FighterId::Volg => self.think_volg(me, player, dist, dir_to_p, near_wall, inp),
            FighterId::Takamura => self.think_takamura(me, player, dist, dir_to_p, inp),
        };

        // Boxing Feint mindgame: occasionally feint neutral Heavy punches to bait weaves/counters!
        if let Some(atk) = out.attack {
            if atk == self.fighter_id.heavy_move()
                && player.state != FighterState::Hitstun
                && dist <= get_move(atk).range + 15.0
                && me.stamina >= 32.0
                && Self::rand01() < if self.is_hard { 0.30 } else { 0.14 }
            {
                self.planned_feint = true;
            }
        }
        out
    }

    fn think_miyata(
        &mut self, me: &Fighter, player: &Fighter, dist: f32, dir_to_p: i8,
        player_approaching: bool, near_wall: bool, mut inp: FighterInput,
    ) -> FighterInput {
        let is_lethal = player.hp <= 16.0;
        let jab = get_move(MoveId::Jab);
        let bctr = get_move(MoveId::BodyCounter);

        if near_wall && dist < 118.0 {
            if !is_lethal && me.weave_cooldown <= 0.0 && Self::rand01() < self.scale_chance(0.55) {
                inp.weave = true;
                inp.move_x = dir_to_p;
                return inp;
            }
            inp.attack = Some(MoveId::Jab);
            self.queued_follow_up = Some(MoveId::BodyCounter);
            return inp;
        }

        if dist < 96.0 {
            if is_lethal || Self::rand01() < self.scale_chance(0.52) {
                inp.attack = Some(MoveId::Jab);
                if is_lethal || Self::rand01() >= 0.55 {
                    self.queued_follow_up = Some(MoveId::BodyCounter);
                } else {
                    self.queued_weave = true;
                }
                return inp;
            }
            if me.weave_cooldown <= 0.0 && Self::rand01() < self.scale_chance(0.5) {
                inp.weave = true;
                inp.move_x = -dir_to_p;
                return inp;
            }
            self.desired_move_x = -dir_to_p;
            inp.move_x = self.desired_move_x;
            return inp;
        }

        if player_approaching && player.state != FighterState::Attack && dist <= 140.0 && me.stamina > 30.0 {
            if dist > 108.0 && Self::rand01() < self.scale_chance(0.42) {
                inp.attack = Some(MoveId::JoltCounter);
                return inp;
            }
            if dist <= jab.range {
                inp.attack = Some(MoveId::Jab);
                if is_lethal || Self::rand01() < self.scale_chance(0.45) {
                    self.queued_follow_up = Some(MoveId::BodyCounter);
                }
                return inp;
            }
        }

        if dist <= 136.0 && (is_lethal || Self::rand01() < self.scale_chance(0.58)) {
            let r = Self::rand01();
            if self.player_guard_duration > 0.65 && dist <= bctr.range {
                inp.attack = Some(MoveId::BodyCounter);
            } else if dist <= jab.range && r < 0.62 {
                inp.attack = Some(MoveId::Jab);
                if is_lethal || Self::rand01() < self.scale_chance(0.5) {
                    self.queued_follow_up = Some(MoveId::BodyCounter);
                }
            } else if dist <= bctr.range && r < 0.84 {
                inp.attack = Some(MoveId::BodyCounter);
            } else if me.stamina > 36.0 && player.state != FighterState::Attack {
                inp.attack = Some(MoveId::JoltCounter);
            }
            return inp;
        }

        self.desired_move_x = if dist > 152.0 {
            dir_to_p
        } else if dist < 118.0 && !near_wall {
            -dir_to_p
        } else {
            let d = Self::rand01();
            if d < 0.42 { dir_to_p } else if !near_wall && d < 0.72 { -dir_to_p } else { 0 }
        };
        inp.move_x = self.desired_move_x;
        inp
    }

    fn think_mashiba(
        &mut self, me: &Fighter, player: &Fighter, dist: f32, dir_to_p: i8,
        player_approaching: bool, near_wall: bool, mut inp: FighterInput,
    ) -> FighterInput {
        let flicker = get_move(MoveId::FlickerJab);
        let chop = get_move(MoveId::ChoppingRight);
        let is_lethal = player.hp <= 16.0;

        if dist >= 112.0 && dist <= flicker.range {
            if dist <= chop.range
                && player.state != FighterState::Attack
                && (self.player_guard_duration > 0.6 || self.burst_count >= 2 || player_approaching)
                && me.stamina >= chop.stamina_cost
                && Self::rand01() < self.scale_chance(0.55)
            {
                inp.attack = Some(MoveId::ChoppingRight);
                self.burst_count = 0;
                return inp;
            }
            if me.stamina >= flicker.stamina_cost && (is_lethal || Self::rand01() < self.scale_chance(0.74)) {
                inp.attack = Some(MoveId::FlickerJab);
                self.burst_count += 1;
                if dist <= chop.range && (is_lethal || Self::rand01() < self.scale_chance(0.52)) {
                    self.queued_follow_up = Some(MoveId::ChoppingRight);
                }
                self.think_timer *= 0.76;
                return inp;
            }
        }

        if dist < 112.0 {
            if is_lethal || near_wall {
                if is_lethal || Self::rand01() < self.scale_chance(0.6) {
                    inp.attack = Some(MoveId::Jab);
                    self.queued_follow_up = Some(MoveId::Liver);
                    return inp;
                }
                if me.weave_cooldown <= 0.0 {
                    inp.weave = true;
                    inp.move_x = dir_to_p;
                    return inp;
                }
            }
            if me.weave_cooldown <= 0.0 && !near_wall && Self::rand01() < self.scale_chance(0.45) {
                inp.weave = true;
                inp.move_x = -dir_to_p;
                return inp;
            }
            if Self::rand01() < self.scale_chance(0.55) {
                inp.attack = Some(MoveId::Jab);
                return inp;
            }
            self.desired_move_x = if near_wall { dir_to_p } else { -dir_to_p };
            inp.move_x = self.desired_move_x;
            return inp;
        }

        self.burst_count = 0;
        self.desired_move_x = if dist > 168.0 { dir_to_p } else { 0 };
        inp.move_x = self.desired_move_x;
        inp
    }

    fn think_sendo(
        &mut self, me: &Fighter, player: &Fighter, dist: f32, dir_to_p: i8, mut inp: FighterInput,
    ) -> FighterInput {
        let smash = get_move(MoveId::Smash);
        let tbody = get_move(MoveId::TigerBody);
        let jab = get_move(MoveId::Jab);
        let tiger_rage = me.hp / me.max_hp < 0.52 || me.knockdowns > 0;
        let is_lethal = player.hp <= 20.0;
        if tiger_rage {
            self.think_timer *= 0.74;
        }

        if dist <= smash.range {
            if self.player_guard_duration > 0.45
                && me.stamina >= smash.stamina_cost
                && Self::rand01() < self.scale_chance(0.76)
            {
                inp.attack = Some(MoveId::Smash);
                return inp;
            }
            let aggro = if is_lethal {
                0.94
            } else if tiger_rage {
                self.scale_chance(0.88)
            } else {
                self.scale_chance(0.78)
            };
            if Self::rand01() < aggro {
                let r = Self::rand01();
                if dist <= jab.range && r < 0.30 {
                    inp.attack = Some(MoveId::Jab);
                    self.queued_follow_up = Some(MoveId::TigerBody);
                } else if dist <= tbody.range && r < 0.66 {
                    inp.attack = Some(MoveId::TigerBody);
                    if me.stamina >= tbody.stamina_cost + smash.stamina_cost
                        && (is_lethal || tiger_rage || Self::rand01() < self.scale_chance(0.66))
                    {
                        self.queued_follow_up = Some(MoveId::Smash);
                    }
                } else if me.stamina >= smash.stamina_cost {
                    inp.attack = Some(MoveId::Smash);
                } else if dist <= jab.range {
                    inp.attack = Some(MoveId::Jab);
                }
                return inp;
            }
        }

        if dist > 112.0 && dist < 220.0 && me.weave_cooldown <= 0.0
            && Self::rand01() < self.scale_chance(if tiger_rage { 0.58 } else { 0.38 })
        {
            inp.weave = true;
            inp.move_x = dir_to_p;
            self.post_weave_punish = true;
            return inp;
        }

        self.desired_move_x = if dist > 86.0 { dir_to_p } else { 0 };
        inp.move_x = self.desired_move_x;
        inp
    }

    fn think_ippo(
        &mut self, me: &Fighter, player: &Fighter, dist: f32, dir_to_p: i8, mut inp: FighterInput,
    ) -> FighterInput {
        let jab = get_move(MoveId::Jab);
        let liver = get_move(MoveId::Liver);
        let gazelle = get_move(MoveId::Gazelle);
        let is_lethal = player.hp <= 18.0;

        // Mid-range Peek-a-Boo step-in weave!
        if dist > 118.0 && dist < 215.0 && me.weave_cooldown <= 0.0 && me.stamina >= 28.0 {
            if Self::rand01() < self.scale_chance(0.46) {
                inp.weave = true;
                inp.move_x = dir_to_p;
                self.post_weave_punish = Self::rand01() < if self.is_hard { 0.72 } else { 0.45 };
                return inp;
            }
        }

        // Inside the pocket: Peek-a-Boo Jab -> Liver Blow -> Gazelle Punch!
        if dist <= jab.range {
            if self.player_guard_duration > 0.55 && dist <= liver.range && me.stamina >= liver.stamina_cost {
                inp.attack = Some(MoveId::Liver);
                if is_lethal || Self::rand01() < self.scale_chance(0.45) {
                    self.queued_follow_up = Some(MoveId::Gazelle);
                }
                return inp;
            }

            let r = Self::rand01();
            if r < 0.50 {
                inp.attack = Some(MoveId::Jab);
                if is_lethal || Self::rand01() < self.scale_chance(0.62) {
                    self.queued_follow_up = Some(MoveId::Liver);
                }
                return inp;
            } else if dist <= liver.range && r < 0.80 && me.stamina >= liver.stamina_cost {
                inp.attack = Some(MoveId::Liver);
                if is_lethal || Self::rand01() < self.scale_chance(0.55) {
                    self.queued_follow_up = Some(MoveId::Gazelle);
                }
                return inp;
            } else if dist <= gazelle.range && me.stamina >= gazelle.stamina_cost {
                inp.attack = Some(MoveId::Gazelle);
                return inp;
            }
        }

        // Slightly outside jab range: Gazelle Punch lunge or step forward aggressively!
        if dist <= gazelle.range && me.stamina >= gazelle.stamina_cost && Self::rand01() < self.scale_chance(0.38) {
            inp.attack = Some(MoveId::Gazelle);
            return inp;
        }

        self.desired_move_x = dir_to_p;
        inp.move_x = self.desired_move_x;
        inp
    }

    fn think_volg(
        &mut self, me: &Fighter, player: &Fighter, dist: f32, dir_to_p: i8, near_wall: bool, mut inp: FighterInput,
    ) -> FighterInput {
        let jab = get_move(MoveId::Jab);
        let wup = get_move(MoveId::WolfUpper);
        let wfang = get_move(MoveId::WhiteFang);
        let is_lethal = player.hp <= 18.0;

        if dist <= jab.range {
            let r = Self::rand01();
            if self.player_guard_duration > 0.5 && r < 0.45 {
                inp.attack = Some(MoveId::BodyJab);
                self.queued_follow_up = Some(MoveId::WolfUpper);
                return inp;
            }
            if r < 0.48 {
                inp.attack = Some(MoveId::Jab);
                if is_lethal || Self::rand01() < self.scale_chance(0.65) {
                    self.queued_follow_up = Some(MoveId::WolfUpper);
                }
                return inp;
            } else if dist <= wup.range && r < 0.80 && me.stamina >= wup.stamina_cost {
                inp.attack = Some(MoveId::WolfUpper);
                if is_lethal || Self::rand01() < self.scale_chance(0.65) {
                    self.queued_follow_up = Some(MoveId::WhiteFang);
                }
                return inp;
            } else if dist <= wfang.range && me.stamina >= wfang.stamina_cost {
                inp.attack = Some(MoveId::WhiteFang);
                return inp;
            }
        }

        if dist <= wfang.range && me.stamina >= wfang.stamina_cost && Self::rand01() < self.scale_chance(0.42) {
            inp.attack = Some(MoveId::WhiteFang);
            return inp;
        }
        if dist > 130.0 && dist < 210.0 && me.weave_cooldown <= 0.0 && Self::rand01() < self.scale_chance(0.4) {
            inp.weave = true;
            inp.move_x = if near_wall { dir_to_p } else { dir_to_p };
            self.post_weave_punish = true;
            return inp;
        }

        self.desired_move_x = dir_to_p;
        inp.move_x = self.desired_move_x;
        inp
    }

    fn think_takamura(
        &mut self, me: &Fighter, player: &Fighter, dist: f32, dir_to_p: i8, mut inp: FighterInput,
    ) -> FighterInput {
        let jab = get_move(MoveId::Jab);
        let hbody = get_move(MoveId::HawkBody);
        let cross = get_move(MoveId::ChampCross);
        let is_lethal = player.hp <= 22.0;

        if dist <= jab.range {
            let r = Self::rand01();
            if self.player_guard_duration > 0.5 && dist <= hbody.range && me.stamina >= hbody.stamina_cost {
                inp.attack = Some(MoveId::HawkBody);
                self.queued_follow_up = Some(MoveId::ChampCross);
                return inp;
            }
            if r < 0.40 {
                inp.attack = Some(MoveId::Jab);
                self.queued_follow_up = Some(MoveId::HawkBody);
                return inp;
            } else if dist <= hbody.range && r < 0.72 && me.stamina >= hbody.stamina_cost {
                inp.attack = Some(MoveId::HawkBody);
                if is_lethal || Self::rand01() < self.scale_chance(0.60) {
                    self.queued_follow_up = Some(MoveId::ChampCross);
                }
                return inp;
            } else if dist <= cross.range && me.stamina >= cross.stamina_cost {
                inp.attack = Some(MoveId::ChampCross);
                return inp;
            }
        }

        if dist <= cross.range && me.stamina >= cross.stamina_cost && Self::rand01() < self.scale_chance(0.46) {
            inp.attack = Some(MoveId::ChampCross);
            return inp;
        }
        if dist > 120.0 && dist < 215.0 && me.weave_cooldown <= 0.0 && Self::rand01() < self.scale_chance(0.44) {
            inp.weave = true;
            inp.move_x = dir_to_p;
            self.post_weave_punish = true;
            return inp;
        }

        self.desired_move_x = dir_to_p;
        inp.move_x = self.desired_move_x;
        inp
    }
}
