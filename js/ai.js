window.IppoGame = window.IppoGame || {};

window.IppoGame.AI = (function () {
  const { FPS, RING, MOVES } = window.IppoGame.Data;

  class RivalAI {
    constructor(fighterId, profile, difficulty = "normal") {
      this.fighterId = fighterId;
      this.profile = profile;
      this.difficulty = difficulty; // "normal" | "hard"
      this.isHard = difficulty === "hard";

      this.thinkTimer = 0.22;
      this.desiredMoveX = 0;
      this.guardTimer = 0;
      this.retreatTimer = 0;
      this.burstCount = 0;
      this.queuedFollowUp = null;
      this.postWeavePunish = false;

      // Pattern tracking & human-like visual reaction gate
      this.lastPlayerMove = null;
      this.lastTrackedInstance = null;
      this.playerRepeatCount = 0;
      this.playerGuardDuration = 0;
      this.reactedToCurrentAttack = false;
      this.attackVisibleTimer = 0;
    }

    scaleChance(base) {
      if (!this.isHard) return base;
      return Math.min(0.84, base * 1.24 + 0.06);
    }

    reactionDelay() {
      const p = this.profile;
      const mult = this.isHard ? 0.68 : 1.0;
      return (p.reactionMin + Math.random() * (p.reactionMax - p.reactionMin)) * mult;
    }

    trackPlayerHabits(dt, player) {
      if (player.isGuarding()) {
        this.playerGuardDuration += dt;
      } else {
        this.playerGuardDuration = Math.max(0, this.playerGuardDuration - dt * 2);
      }

      if (player.state === "attack" && player.movePhase === "startup" && player.currentMove) {
        this.attackVisibleTimer += dt;
        if (player.currentMove !== this.lastTrackedInstance) {
          this.lastTrackedInstance = player.currentMove;
          this.reactedToCurrentAttack = false;
          this.attackVisibleTimer = dt;
          if (player.currentMove === this.lastPlayerMove) {
            this.playerRepeatCount++;
          } else {
            this.lastPlayerMove = player.currentMove;
            this.playerRepeatCount = 1;
          }
        }
      } else if (player.state !== "attack") {
        this.lastTrackedInstance = null;
        this.reactedToCurrentAttack = false;
        this.attackVisibleTimer = 0;
      }
    }

    // Pick a move whose startup ACTUALLY beats the opponent's remaining startup frames!
    // Never throws a slow 16F move into a 5F jab or 10F liver blow!
    pickInterruptMove(self, dist, playerRemStartupF) {
      if (self.stamina < 12) return null;
      // Can Mashiba's 8F Flicker Jab interrupt cleanly?
      if (
        this.fighterId === "mashiba" &&
        dist <= MOVES.flickerJab.range &&
        MOVES.flickerJab.startupF < playerRemStartupF
      ) {
        return "flickerJab";
      }
      // Fast 5F Jab interrupts 10F Liver Blow & 14F Gazelle Punch cleanly!
      if (dist <= MOVES.jab.range && MOVES.jab.startupF < playerRemStartupF) {
        return "jab";
      }
      return null;
    }

    // Pick the best punish move that actually lands before the player's recovery ends!
    pickPunishMove(self, dist, playerRemRecoveryF) {
      if (self.stamina < 14) return null;
      const specKey = this.profile.specialMove;
      const spec = MOVES[specKey];

      if (
        self.stamina >= spec.staminaCost &&
        dist <= spec.range &&
        spec.startupF <= playerRemRecoveryF + 2
      ) {
        return specKey;
      }
      if (
        self.stamina >= MOVES.liver.staminaCost &&
        dist <= MOVES.liver.range &&
        MOVES.liver.startupF <= playerRemRecoveryF + 1
      ) {
        return "liver";
      }
      if (
        this.fighterId === "mashiba" &&
        dist <= MOVES.flickerJab.range &&
        MOVES.flickerJab.startupF <= playerRemRecoveryF + 1
      ) {
        return "flickerJab";
      }
      if (dist <= MOVES.jab.range && MOVES.jab.startupF <= playerRemRecoveryF + 1) {
        return "jab";
      }
      return null;
    }

    getInput(dt, self, player) {
      const input = {
        moveX: 0,
        guard: false,
        weave: false,
        attack: null,
        dempsey: false,
      };

      if (self.state === "down" || player.state === "down") {
        this.queuedFollowUp = null;
        this.burstCount = 0;
        this.postWeavePunish = false;
        this.guardTimer = 0;
        this.retreatTimer = 0;
        return input;
      }

      this.trackPlayerHabits(dt, player);

      const dist = Math.abs(player.x - self.x);
      const dirToPlayer = player.x >= self.x ? 1 : -1;
      const playerApproaching = player.vx * dirToPlayer < -40;
      const nearWall =
        (dirToPlayer > 0 && self.x < RING.left + 125) ||
        (dirToPlayer < 0 && self.x > RING.right - 125);

      // 1. Execute queued cancel follow-up (Jab -> Liver, Flicker -> Chopping Right, Jab -> Weave)
      if (this.queuedFollowUp && self.state === "attack" && self.moveConnectResult) {
        if (this.queuedFollowUp === "weave" && self.canCancelInto("weave") && !nearWall) {
          input.weave = true;
          input.moveX = -dirToPlayer;
          this.queuedFollowUp = null;
          return input;
        }
        if (self.canCancelInto(this.queuedFollowUp)) {
          input.attack = this.queuedFollowUp;
          this.queuedFollowUp = null;
          return input;
        }
      }

      // 2. Post-weave counter! (Classic Miyata / Sendo slip -> immediate counter!)
      if (this.postWeavePunish && self.canAct()) {
        this.postWeavePunish = false;
        const specRange = MOVES[this.profile.specialMove].range;
        if (dist <= specRange && self.stamina > 22) {
          input.attack = this.profile.specialMove;
          this.thinkTimer = this.reactionDelay();
          return input;
        }
      }

      // 3. Active guard timer (drop guard early to block-punish unsafe recovery!)
      if (this.guardTimer > 0) {
        this.guardTimer -= dt;
        if (
          player.state === "attack" &&
          player.movePhase === "recovery" &&
          self.state !== "blockstun"
        ) {
          const pRemRecF = Math.round(player.moveTimer * FPS);
          const punishMove = this.pickPunishMove(self, dist, pRemRecF);
          if (punishMove && Math.random() < (this.isHard ? 0.78 : 0.48)) {
            this.guardTimer = 0;
            input.attack = punishMove;
            this.thinkTimer = this.reactionDelay();
            return input;
          }
        }
        // Don't keep guarding thin air if player backed away and isn't attacking
        if (player.state !== "attack" && dist > 145) {
          this.guardTimer = 0;
        } else {
          input.guard = true;
          return input;
        }
      }

      if (this.retreatTimer > 0) {
        this.retreatTimer -= dt;
        if (nearWall) {
          this.retreatTimer = 0;
        } else {
          input.moveX = -dirToPlayer;
          return input;
        }
      }

      // 4. Reactive Defense, Frame-Valid Interrupts & Whiff Punishing
      if (player.state === "attack") {
        // A) Player whiffed or is in vulnerable recovery -> FRAME-VALID WHIFF PUNISH!
        if (player.movePhase === "recovery" && self.canAct() && !this.reactedToCurrentAttack) {
          const pRemRecF = Math.round(player.moveTimer * FPS);
          const punishMove = this.pickPunishMove(self, dist, pRemRecF);
          if (punishMove) {
            this.reactedToCurrentAttack = true;
            const punishChance =
              this.fighterId === "miyata"
                ? this.scaleChance(0.62)
                : this.scaleChance(0.46);
            if (Math.random() < punishChance) {
              input.attack = punishMove;
              this.thinkTimer = this.reactionDelay();
              return input;
            }
          }
        }

        // B) Player is starting up an attack within threat range -> HUMAN REACTION GATE + NORMALIZED WEIGHTS!
        // Never frame-1 input-read an unpredicted 5F jab: require visual reaction time
        // (~7F Hard / ~9F Normal) unless the player is repeating the same opener (a habit read!).
        const minVisualReact = this.isHard ? 0.11 : 0.15;
        const isHabitRead = this.playerRepeatCount >= 2;
        const canReactNow =
          player.currentMove === "dempsey" ||
          this.attackVisibleTimer >= minVisualReact ||
          (isHabitRead && this.attackVisibleTimer >= 0.04);

        if (
          player.movePhase === "startup" &&
          self.canAct() &&
          dist < 156 &&
          !this.reactedToCurrentAttack &&
          canReactNow
        ) {
          this.reactedToCurrentAttack = true;

          // Against Dempsey Roll: weave away or guard (don't trade blindly)
          if (player.currentMove === "dempsey") {
            if (self.weaveCooldown <= 0 && !nearWall && Math.random() < this.scaleChance(0.5)) {
              input.weave = true;
              input.moveX = -dirToPlayer;
              this.postWeavePunish = this.fighterId === "miyata";
              this.thinkTimer = 0.26;
              return input;
            }
            this.guardTimer = 0.34;
            input.guard = true;
            return input;
          }

          const pRemStartupF = Math.round(player.moveTimer * FPS);
          const interruptMove = this.pickInterruptMove(self, dist, pRemStartupF);
          const spamBoost = this.playerRepeatCount >= 3 ? (this.isHard ? 0.14 : 0.08) : 0;

          // Properly normalized weighted choice (never overflows 100%!)
          const wGuard = this.profile.guardChance * (this.isHard ? 1.15 : 1.0) + spamBoost;
          const wWeave =
            self.weaveCooldown <= 0
              ? this.profile.weaveChance * (this.isHard ? 1.15 : 1.0) + spamBoost * 0.6
              : 0;
          const wInterrupt = interruptMove
            ? this.profile.counterTendency * (this.isHard ? 1.1 : 0.9)
            : 0;
          // Human-like imperfection weight so the AI remains fun and defeatable!
          const wMiss = this.isHard ? 0.16 : 0.32;

          const total = wGuard + wWeave + wInterrupt + wMiss;
          const r = Math.random() * total;

          if (r < wGuard) {
            this.guardTimer = this.randRange(0.22, 0.36);
            input.guard = true;
            this.thinkTimer = 0.18;
            return input;
          } else if (r < wGuard + wWeave) {
            input.weave = true;
            // Escape forward if cornered, otherwise slip according to style
            input.moveX = nearWall
              ? dirToPlayer
              : this.fighterId === "sendo"
              ? dirToPlayer
              : -dirToPlayer;
            this.postWeavePunish = Math.random() < (this.isHard ? 0.72 : 0.45);
            this.thinkTimer = this.reactionDelay() * 0.85;
            return input;
          } else if (r < wGuard + wWeave + wInterrupt && interruptMove) {
            input.attack = interruptMove;
            if (interruptMove === "jab" && Math.random() < this.scaleChance(0.55)) {
              this.queuedFollowUp = "liver";
            }
            this.thinkTimer = this.reactionDelay();
            return input;
          }
          // Otherwise wMiss: AI fails to react in time — player's offense lands!
        }
      }

      // 5. Boss-Specific Neutral & Corner-Escape Strategy Loop
      this.thinkTimer -= dt;
      if (this.thinkTimer > 0) {
        // Never keep walking into the wall
        if (nearWall && this.desiredMoveX === -dirToPlayer) {
          this.desiredMoveX = 0;
        }
        input.moveX = this.desiredMoveX;
        return input;
      }

      this.thinkTimer = this.reactionDelay();

      // Low stamina recovery
      const lowStaminaThreshold = this.fighterId === "sendo" ? 16 : 24;
      if (self.stamina < lowStaminaThreshold) {
        if (!nearWall && this.fighterId !== "sendo") {
          this.retreatTimer = 0.32;
          this.desiredMoveX = -dirToPlayer;
          input.moveX = this.desiredMoveX;
        } else {
          this.guardTimer = 0.26;
          input.guard = true;
        }
        return input;
      }

      if (this.fighterId === "miyata") {
        return this.thinkMiyata(self, player, dist, dirToPlayer, playerApproaching, nearWall, input);
      }
      if (this.fighterId === "mashiba") {
        return this.thinkMashiba(self, player, dist, dirToPlayer, playerApproaching, nearWall, input);
      }
      if (this.fighterId === "sendo") {
        return this.thinkSendo(self, player, dist, dirToPlayer, nearWall, input);
      }

      input.moveX = this.desiredMoveX;
      return input;
    }

    // =========================================================================
    // ICHIRO MIYATA: Crisp 5F Jabs, out-boxer spacing, smart corner escape & Jolt Counter!
    // =========================================================================
    thinkMiyata(self, player, dist, dirToPlayer, playerApproaching, nearWall, input) {
      const isLethal = player.hp <= 16;

      // Corner escape! Never stand still pinned on the ropes
      if (nearWall && dist < 118) {
        if (!isLethal && self.weaveCooldown <= 0 && Math.random() < this.scaleChance(0.55)) {
          input.weave = true;
          input.moveX = dirToPlayer;
          return input;
        }
        input.attack = "jab";
        this.queuedFollowUp = "liver";
        return input;
      }

      // Crowded in the pocket (not cornered): finish lethal HP with Jab -> Liver, otherwise mix Jab -> Weave!
      if (dist < 96) {
        if (isLethal || Math.random() < this.scaleChance(0.52)) {
          input.attack = "jab";
          this.queuedFollowUp = isLethal ? "liver" : Math.random() < 0.55 ? "weave" : "liver";
          return input;
        }
        if (self.weaveCooldown <= 0 && Math.random() < this.scaleChance(0.5)) {
          input.weave = true;
          input.moveX = -dirToPlayer;
          return input;
        }
        this.desiredMoveX = -dirToPlayer;
        input.moveX = this.desiredMoveX;
        return input;
      }

      // Player walking straight in (not already swinging): intercept with Jab or proactive Jolt Counter!
      if (playerApproaching && player.state !== "attack" && dist <= 140 && self.stamina > 30) {
        if (dist > 108 && Math.random() < this.scaleChance(0.42)) {
          input.attack = "joltCounter";
          return input;
        }
        if (dist <= MOVES.jab.range) {
          input.attack = "jab";
          if (isLethal || Math.random() < this.scaleChance(0.45)) this.queuedFollowUp = "liver";
          return input;
        }
      }

      // Active out-boxer neutral poking (96..138px): mostly fast Jabs & Liver Blows, occasional Jolt!
      if (dist <= 136 && (isLethal || Math.random() < this.scaleChance(0.58))) {
        const r = Math.random();
        if (this.playerGuardDuration > 0.65 && dist <= MOVES.liver.range) {
          input.attack = "liver";
        } else if (dist <= MOVES.jab.range && r < 0.62) {
          input.attack = "jab";
          if (isLethal || Math.random() < this.scaleChance(0.5)) this.queuedFollowUp = "liver";
        } else if (dist <= MOVES.liver.range && r < 0.84) {
          input.attack = "liver";
        } else if (self.stamina > 36 && player.state !== "attack") {
          input.attack = "joltCounter";
        }
        return input;
      }

      // Out-boxer fencing footwork (stay around 120..150px, never back into ropes!)
      if (dist > 152) {
        this.desiredMoveX = dirToPlayer;
      } else if (dist < 118 && !nearWall) {
        this.desiredMoveX = -dirToPlayer;
      } else {
        const dance = Math.random();
        this.desiredMoveX =
          dance < 0.42 ? dirToPlayer : !nearWall && dance < 0.72 ? -dirToPlayer : 0;
      }
      input.moveX = this.desiredMoveX;
      return input;
    }

    // =========================================================================
    // RYO MASHIBA: Hitman Flicker Jab wall + Flicker -> Chopping Right trap!
    // =========================================================================
    thinkMashiba(self, player, dist, dirToPlayer, playerApproaching, nearWall, input) {
      const flickerRange = MOVES.flickerJab.range; // 182px
      const chopRange = MOVES.choppingRight.range; // 150px
      const isLethal = player.hp <= 16;

      // Sweet-spot Hitman Flicker range (112..182px)
      if (dist >= 112 && dist <= flickerRange) {
        if (
          dist <= chopRange &&
          player.state !== "attack" &&
          (this.playerGuardDuration > 0.6 || this.burstCount >= 2 || playerApproaching) &&
          self.stamina > 32 &&
          Math.random() < this.scaleChance(0.55)
        ) {
          input.attack = "choppingRight";
          this.burstCount = 0;
          return input;
        }

        if (isLethal || Math.random() < this.scaleChance(0.74)) {
          input.attack = "flickerJab";
          this.burstCount++;
          if (dist <= chopRange && (isLethal || Math.random() < this.scaleChance(0.52))) {
            this.queuedFollowUp = "choppingRight";
          }
          this.thinkTimer *= 0.76;
          return input;
        }
      }

      // Inside Mashiba's weak close zone (<112px): finish lethal HP or fight out with fast Jab!
      if (dist < 112) {
        if (isLethal || nearWall) {
          if (isLethal || Math.random() < this.scaleChance(0.6)) {
            input.attack = "jab";
            this.queuedFollowUp = "liver";
            return input;
          }
          if (self.weaveCooldown <= 0) {
            input.weave = true;
            input.moveX = dirToPlayer;
            return input;
          }
        }
        if (self.weaveCooldown <= 0 && !nearWall && Math.random() < this.scaleChance(0.45)) {
          input.weave = true;
          input.moveX = -dirToPlayer;
          return input;
        }
        if (Math.random() < this.scaleChance(0.55)) {
          input.attack = "jab";
          return input;
        }
        this.desiredMoveX = nearWall ? dirToPlayer : -dirToPlayer;
        input.moveX = this.desiredMoveX;
        return input;
      }

      this.burstCount = 0;
      this.desiredMoveX = dist > 168 ? dirToPlayer : 0;
      input.moveX = this.desiredMoveX;
      return input;
    }

    // =========================================================================
    // TAKESHI SENDO: Relentless Naniwa Tiger pressure, Jab -> Liver -> Smash!
    // =========================================================================
    thinkSendo(self, player, dist, dirToPlayer, nearWall, input) {
      const tigerRage = self.hp / self.maxHp < 0.52 || self.knockdowns > 0;
      const isLethal = player.hp <= 20;
      if (tigerRage) {
        this.thinkTimer *= 0.74;
      }

      // Close-quarters brawler war!
      if (dist <= 134) {
        // Punish passive blocking with guard-shredding SMASH (threatens GUARD CRUSH!)
        if (
          this.playerGuardDuration > 0.45 &&
          self.stamina >= MOVES.smash.staminaCost &&
          Math.random() < this.scaleChance(0.76)
        ) {
          input.attack = "smash";
          return input;
        }

        const aggro = isLethal ? 0.94 : tigerRage ? this.scaleChance(0.88) : this.scaleChance(0.78);
        if (Math.random() < aggro) {
          const r = Math.random();
          if (dist <= MOVES.jab.range && r < 0.36) {
            input.attack = "jab";
            this.queuedFollowUp = "liver";
          } else if (dist <= MOVES.liver.range && r < 0.68) {
            // Sendo chains Liver Blow -> SMASH on hit!
            input.attack = "liver";
            if (self.stamina >= MOVES.liver.staminaCost + MOVES.smash.staminaCost && (isLethal || tigerRage || Math.random() < this.scaleChance(0.62))) {
              this.queuedFollowUp = "smash";
            }
          } else if (self.stamina >= MOVES.smash.staminaCost) {
            // Sendo's Smash has light-jab armor so he can fearlessly throw it in neutral!
            input.attack = "smash";
          } else if (dist <= MOVES.jab.range) {
            input.attack = "jab";
          }
          return input;
        }
      }

      // Aggressive forward weave to slip through jabs and close into Smash range!
      if (
        dist > 112 &&
        dist < 220 &&
        self.weaveCooldown <= 0 &&
        Math.random() < this.scaleChance(tigerRage ? 0.58 : 0.38)
      ) {
        input.weave = true;
        input.moveX = dirToPlayer;
        this.postWeavePunish = true;
        return input;
      }

      this.desiredMoveX = dist > 86 ? dirToPlayer : 0;
      input.moveX = this.desiredMoveX;
      return input;
    }

    randRange(min, max) {
      return min + Math.random() * (max - min);
    }
  }

  return RivalAI;
})();
