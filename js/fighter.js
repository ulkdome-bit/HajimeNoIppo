window.IppoGame = window.IppoGame || {};

window.IppoGame.Fighter = (function () {
  const { FPS, FRAME, RING, MOVES } = window.IppoGame.Data;
  const Audio = window.IppoGame.Audio;
  const DebugLog = window.IppoGame.DebugLog;

  // Classic fighting game combo scaling curve (prevents touch-of-death)
  const COMBO_SCALING = [1.0, 0.88, 0.76, 0.65, 0.55, 0.48];

  class Fighter {
    constructor(config, startX, facing, isPlayer = false) {
      this.config = config;
      this.isPlayer = isPlayer;
      this.x = startX;
      this.y = RING.floorY;
      this.vx = 0;
      this.facing = facing;

      this.maxHp = config.maxHp;
      this.hp = config.maxHp;
      this.hpTrail = config.maxHp; // Delayed white/gold combo damage trail!
      this.hpTrailDelay = 0;
      this.maxStamina = config.maxStamina;
      this.stamina = config.maxStamina;
      this.spirit = 0;

      // State timers & walk cycle
      this.state = "idle";
      this.stateTimer = 0;
      this.animTime = 0;
      this.walkCycle = 0;
      this.walkDir = 0; // 1 = walking forward, -1 = backing up
      this.lastStepHalf = 0;

      // Attack & Cancel Window tracking
      this.currentMove = null;
      this.movePhase = "none"; // startup, active, recovery
      this.moveTimer = 0;
      this.moveHitApplied = false;
      this.moveConnectResult = null; // null | "hit" | "block"
      this.dempseyHitTimer = 0;
      this.dempseySwingSide = 1;

      // Weave / Dodge
      this.weaveCooldown = 0;
      this.invulnTimer = 0;
      this.weaveDir = 1;

      // Combo tracking (hits received while in continuous hitstun)
      this.comboTaken = 0;
      this.comboDisplay = 0;
      this.comboDisplayTimer = 0;

      // Knockdowns & Game-Feel FX
      this.knockdowns = 0;
      this.downRecoverProgress = 0;
      this.flashTimer = 0;
      this.guardFlashTimer = 0;
      this.cancelFlashTimer = 0;
      this.hitVibrate = 0; // Horizontal vibration amplitude during hitstop!
      this.staminaRegenDelay = 0;
      this.eyeGlowTimer = 0;
      this.eyeTrail = [];
      this.cutInCooldown = 0;

      // Live frame-data history (for Training / Frame Meter overlay)
      this.frameHistory = [];

      // Match stats
      this.stats = {
        landed: 0,
        thrown: 0,
        counters: 0,
        punishes: 0,
        weaves: 0,
        maxCombo: 0,
      };
    }

    resetForRound(startX, facing) {
      this.x = startX;
      this.y = RING.floorY;
      this.vx = 0;
      this.facing = facing;
      this.hp = Math.min(this.maxHp, this.hp + this.maxHp * 0.25);
      this.hpTrail = this.hp;
      this.hpTrailDelay = 0;
      this.stamina = this.maxStamina;
      this.state = "idle";
      this.stateTimer = 0;
      this.currentMove = null;
      this.movePhase = "none";
      this.moveConnectResult = null;
      this.invulnTimer = 0;
      this.weaveCooldown = 0;
      this.flashTimer = 0;
      this.comboTaken = 0;
      this.eyeTrail = [];
    }

    canAct() {
      return this.state === "idle" || this.state === "walk" || this.state === "guard";
    }

    // Can we cancel our current attack into `nextAction`?
    canCancelInto(nextAction) {
      if (this.state !== "attack" || !this.currentMove || !this.moveConnectResult) return false;
      const move = MOVES[this.currentMove];
      if (!move || !move.cancelsInto || !move.cancelsInto.includes(nextAction)) return false;
      if (this.moveConnectResult === "block" && !move.cancelOnBlock) return false;
      // Allow canceling during active or early recovery frames after contact
      return this.movePhase === "active" || this.movePhase === "recovery";
    }

    isGuarding() {
      return this.state === "guard" || this.state === "blockstun";
    }

    isInvulnerable() {
      return this.invulnTimer > 0 || this.state === "down";
    }

    startWeave(dir, isCancel = false) {
      if ((!this.canAct() && !isCancel) || this.weaveCooldown > 0 || this.stamina < 12) return false;
      this.state = "weave";
      this.stateTimer = 15 * FRAME; // 15F total weave
      this.invulnTimer = 12 * FRAME; // 12F invuln frames
      this.weaveCooldown = 26 * FRAME;
      this.weaveDir = dir !== 0 ? dir : this.facing;
      this.currentMove = null;
      this.movePhase = "none";
      this.moveConnectResult = null;
      this.stamina = Math.max(0, this.stamina - 12);
      this.staminaRegenDelay = 0.35;
      this.vx = this.weaveDir * 440;
      this.eyeGlowTimer = 0.32;
      Audio.playWeave();
      return true;
    }

    startMove(moveKey, game, isCancel = false) {
      if (!this.canAct() && !isCancel) return false;
      const move = MOVES[moveKey];
      if (!move) return false;

      if (moveKey === "dempsey") {
        if (this.spirit < 100) return false;
        this.spirit = 0;
        this.eyeGlowTimer = 1.8;
        Audio.playJetEngine();
        if (game) {
          game.triggerCutIn(this.config, move.jpName, move.name, 0.62);
          game.triggerSpeedLines(1.75, "#0f0f13");
        }
      } else {
        if (this.stamina < 5) return false;
        this.stamina = Math.max(0, this.stamina - move.staminaCost);
        this.staminaRegenDelay = 0.40;
        Audio.playWhoosh(moveKey === "jab" || moveKey === "flickerJab" ? 1.25 : 0.85);

        if (move.eyeGlow) {
          this.eyeGlowTimer = 0.55;
        }
        if (move.cutIn && game && this.cutInCooldown <= 0) {
          this.cutInCooldown = 6.0;
          game.triggerCutIn(this.config, move.jpName, move.name, 0.46);
        }
      }

      this.state = "attack";
      this.currentMove = moveKey;
      this.movePhase = "startup";
      this.moveTimer = move.startup;
      this.moveHitApplied = false;
      this.moveConnectResult = null;
      this.dempseyHitTimer = 0;
      this.dempseySwingSide = 1;
      if (moveKey !== "dempsey") {
        this.stats.thrown++;
      }
      return true;
    }

    // Apply corner pushback rule: if defender is at the ropes, push attacker back instead!
    applyPushback(attacker, amount) {
      const atLeftWall = this.x <= RING.left + 8 && attacker.facing < 0;
      const atRightWall = this.x >= RING.right - 8 && attacker.facing > 0;
      if (atLeftWall || atRightWall) {
        attacker.vx = -attacker.facing * amount * 0.9;
        this.vx = 0;
      } else {
        this.vx = attacker.facing * amount;
      }
    }

    takeHit(attacker, moveKey, game) {
      const move = MOVES[moveKey];
      if (!move) return;

      // Invulnerable weave slip!
      if (this.isInvulnerable()) {
        if (this.state === "weave") {
          this.spirit = Math.min(100, this.spirit + 15);
          this.stats.weaves++;
          this.eyeGlowTimer = 0.5;
          game.spawnPopup(this.x, this.y - 180, "スッ…", "SLIP!", "#0f0f13", 1.1);
          if (DebugLog) {
            DebugLog.logEvent("SLIP", {
              defender: this.config.shortName,
              avoidedMove: moveKey,
            });
          }
        }
        return;
      }

      // Check if defender armors through a light jab (e.g., Sendo's Smash!)
      const defenderMove = this.currentMove ? MOVES[this.currentMove] : null;
      const armoredThrough =
        defenderMove &&
        defenderMove.lightArmor &&
        this.state === "attack" &&
        this.movePhase === "startup" &&
        move.hitType === "light";

      // Fighting game hit states (never flag as COUNTER when defender armors through!):
      // 1) COUNTER HIT: struck during attack startup or active frames (and NOT armored)
      // 2) PUNISH (Whiff/Block Punish): struck during vulnerable attack recovery frames
      const isCounter =
        !armoredThrough &&
        this.state === "attack" &&
        (this.movePhase === "startup" || this.movePhase === "active") &&
        this.currentMove !== "dempsey";

      const isPunish =
        !armoredThrough &&
        this.state === "attack" &&
        this.movePhase === "recovery" &&
        this.currentMove !== "dempsey";

      const isBlocked = this.isGuarding() && moveKey !== "dempsey";
      const lowStaminaPenalty = attacker.stamina <= 0 ? 0.65 : 1.0;

      // Remaining attacker frames (for exact real-time frame advantage calculation!)
      const attackerRemF = Math.round(
        ((attacker.movePhase === "active" ? attacker.moveTimer + move.recovery : attacker.moveTimer) * FPS)
      );

      if (isBlocked) {
        attacker.moveConnectResult = "block";
        const chip = Math.max(1, Math.round(move.guardDamage * 0.35 * lowStaminaPenalty));
        this.hp = Math.max(1, this.hp - chip);
        this.hpTrailDelay = Math.max(this.hpTrailDelay, 0.25);
        this.stamina = Math.max(0, this.stamina - move.guardDamage * 1.05);
        this.guardFlashTimer = 0.14;
        this.hitVibrate = 3.5;

        // TRUE GUARD CRUSH! Blocking at 0 stamina shatters guard into 26F stagger!
        if (this.stamina <= 0) {
          this.stamina = Math.round(this.maxStamina * 0.35); // prevent infinite guard-crush loop
          this.state = "hitstun";
          this.stateTimer = 26 * FRAME;
          this.applyPushback(attacker, move.knockback * 3.8);
          this.flashTimer = 0.22;
          this.hitVibrate = 7;
          attacker.spirit = Math.min(100, attacker.spirit + 16);
          Audio.playGuardCrush();
          Audio.playCrowdRoar(1.1);
          game.spawnSweat(this.x - this.facing * 20, this.y - 135, attacker.facing, 14);
          game.spawnImpactStar(this.x - this.facing * 16, this.y - 135, 62, "#f59e0b");
          game.spawnPopup(this.x, this.y - 178, "ガードクラッシュ!!", "GUARD CRUSH!", "#f59e0b", 1.45);
          game.addHitstop(10 * FRAME);
          game.addShake(14);
          game.triggerImpactInvert(0.09);
          game.triggerSpeedLines(0.42, "#0f0f13");
          game.triggerCameraPunch(1.12, 0.35);
          game.triggerSlowMo(0.55, 0.22);
          if (attacker.isPlayer) {
            game.recordFrameData(move, "CRUSH", 26 - attackerRemF);
          }
          if (DebugLog) {
            DebugLog.logEvent("GUARD_CRUSH", {
              attacker: attacker.config.shortName,
              move: moveKey,
              advF: 26 - attackerRemF,
            });
          }
          return;
        }

        this.state = "blockstun";
        this.stateTimer = move.blockstun;
        this.applyPushback(attacker, move.knockback * 2.5);

        this.spirit = Math.min(100, this.spirit + 6);
        attacker.spirit = Math.min(100, attacker.spirit + 3);
        Audio.playBlock();
        game.spawnSweat(this.x - this.facing * 24, this.y - 135, attacker.facing, 5);
        game.spawnPopup(this.x, this.y - 170, "ガッ!", "GUARD", "#334155", 0.92);
        game.addHitstop(move.blockstop);
        game.addShake(4);

        const adv = move.blockstunF - attackerRemF;
        if (attacker.isPlayer) {
          game.recordFrameData(move, "BLOCK", adv);
        }
        if (DebugLog) {
          DebugLog.logEvent("BLOCK", {
            attacker: attacker.config.shortName,
            move: moveKey,
            chip,
            advF: adv,
          });
        }
        return;
      }

      // Clean Hit, Counter Hit, or Whiff/Block Punish!
      attacker.moveConnectResult = "hit";

      // Update combo counter & apply combo damage scaling
      if (this.state === "hitstun") {
        this.comboTaken++;
      } else {
        this.comboTaken = 1;
      }
      if (this.comboTaken >= 2) {
        attacker.comboDisplay = this.comboTaken;
        attacker.comboDisplayTimer = 1.4;
        if (this.comboTaken > attacker.stats.maxCombo) {
          attacker.stats.maxCombo = this.comboTaken;
        }
      }

      const scaleIdx = Math.min(COMBO_SCALING.length - 1, this.comboTaken - 1);
      const comboScale = COMBO_SCALING[scaleIdx];

      let dmg = move.damage * lowStaminaPenalty * comboScale;
      let bonusHitstunF = 0;

      if (armoredThrough) {
        dmg = Math.max(1, Math.round(dmg * 0.6)); // Reduced damage when armored through!
      } else if (isCounter) {
        dmg = Math.round(dmg * 1.5);
        bonusHitstunF = 6; // +6F Counter Hitstun for follow-up combos!
        attacker.stats.counters++;
        attacker.eyeGlowTimer = 0.7;
      } else if (isPunish) {
        dmg = Math.round(dmg * 1.25);
        bonusHitstunF = 4; // +4F Punish Hitstun!
        attacker.stats.punishes++;
        attacker.eyeGlowTimer = 0.55;
      } else {
        dmg = Math.max(1, Math.round(dmg));
      }

      this.hp = Math.max(0, this.hp - dmg);
      this.hpTrailDelay = 0.42; // Hold delayed damage bar during combo!
      this.hitVibrate = armoredThrough ? 2.5 : isCounter ? 7.5 : move.hitType === "heavy" ? 5.5 : 3;
      attacker.stats.landed++;
      attacker.spirit = Math.min(
        100,
        attacker.spirit + move.spiritGain + (isCounter ? 12 : isPunish ? 8 : 0)
      );
      this.spirit = Math.min(100, this.spirit + 6);

      this.flashTimer = armoredThrough ? 0.08 : isCounter ? 0.2 : 0.12;
      if (!armoredThrough) {
        this.applyPushback(attacker, move.knockback * (isCounter ? 4.8 : 3.4));
      }

      const totalHitstunF = move.hitstunF + bonusHitstunF;
      if (!armoredThrough && this.currentMove !== "dempsey") {
        this.state = "hitstun";
        this.stateTimer = totalHitstunF * FRAME;
        this.currentMove = null;
        this.movePhase = "none";
        this.moveConnectResult = null;
      }

      const adv = armoredThrough ? -attackerRemF : totalHitstunF - attackerRemF;
      const hitKind = armoredThrough ? "ARMOR" : isCounter ? "COUNTER" : isPunish ? "PUNISH" : "HIT";
      if (attacker.isPlayer) {
        game.recordFrameData(move, hitKind, adv);
      }
      if (DebugLog) {
        DebugLog.logEvent(hitKind, {
          attacker: attacker.config.shortName,
          move: moveKey,
          dmg,
          combo: this.comboTaken,
          advF: adv,
        });
      }

      const hitY = move.height === "body" ? this.y - 102 : this.y - 152;
      const hitX = this.x - this.facing * 14;

      if (armoredThrough) {
        Audio.playBlock();
        game.spawnSweat(hitX, hitY, attacker.facing, 5);
        game.spawnImpactStar(hitX, hitY, 34, "#f59e0b");
        game.spawnPopup(this.x, this.y - 182, "耐えた!!", "ARMORED!", "#f59e0b", 1.25);
        game.addHitstop(3 * FRAME);
        game.addShake(4);
      } else {
        Audio.playHit(isCounter ? "counter" : move.hitType, this.comboTaken);
        game.spawnSweat(hitX, hitY, attacker.facing, isCounter ? 16 : move.hitType === "heavy" ? 12 : 6);
        game.spawnImpactStar(
          hitX,
          hitY,
          isCounter ? 66 : move.hitType === "heavy" ? 48 : 28,
          isCounter ? "#d92626" : isPunish ? "#f59e0b" : "#0f0f13"
        );

        if (isCounter) {
          Audio.playCrowdRoar(0.95);
          game.spawnPopup(hitX, hitY - 46, "カウンター!!", "COUNTER HIT!", "#d92626", 1.55);
          game.addHitstop(move.hitstop + 4 * FRAME);
          game.addShake(15);
          game.triggerImpactInvert(0.12);
          game.triggerSpeedLines(0.5, "#0f0f13");
          game.triggerCameraPunch(1.13, 0.34);
          game.triggerSlowMo(0.55, 0.2);
        } else if (isPunish) {
          game.spawnPopup(hitX, hitY - 44, "パニッシュ!!", "WHIFF PUNISH!", "#f59e0b", 1.38);
          game.addHitstop(move.hitstop + 2 * FRAME);
          game.addShake(11);
          game.triggerSpeedLines(0.35, "#0f0f13");
        } else {
          game.spawnPopup(
            hitX,
            hitY - 36,
            move.sfxText,
            move.sfxSub,
            move.hitType === "heavy" ? "#d92626" : "#0f0f13",
            move.hitType === "heavy" ? 1.32 : 1.0
          );
          game.addHitstop(move.hitstop);
          game.addShake(move.hitType === "heavy" ? 10 : 4.5);
          if (move.hitType === "heavy" && moveKey !== "dempsey") {
            game.triggerSpeedLines(0.32, "#0f0f13");
          }
        }
      }

      if (this.hp <= 0) {
        this.goDown(attacker, game);
      }
    }

    goDown(attacker, game) {
      this.state = "down";
      this.knockdowns++;
      this.currentMove = null;
      this.movePhase = "none";
      this.moveConnectResult = null;
      this.comboTaken = 0;
      this.vx = attacker.facing * 260;
      this.downRecoverProgress = 0;
      Audio.playDown();
      Audio.playCrowdRoar(1.35);
      game.triggerImpactInvert(0.2);
      game.addHitstop(0.22);
      game.addShake(20);
      game.triggerCameraPunch(1.18, 0.65);
      game.triggerSlowMo(0.24, 0.55);
      game.onFighterDown(this);
    }

    // Record current frame state for the Training / Frame Meter HUD
    recordFrameTick() {
      let tag = "idle";
      if (this.state === "attack") tag = this.movePhase; // startup, active, recovery
      else if (this.state === "hitstun") tag = "hitstun";
      else if (this.state === "blockstun") tag = "blockstun";
      else if (this.state === "weave") tag = "weave";
      this.frameHistory.push(tag);
      if (this.frameHistory.length > 48) {
        this.frameHistory.shift();
      }
    }

    update(dt, opponent, input, game) {
      this.animTime += dt;

      if (this.weaveCooldown > 0) this.weaveCooldown = Math.max(0, this.weaveCooldown - dt);
      if (this.invulnTimer > 0) this.invulnTimer = Math.max(0, this.invulnTimer - dt);
      if (this.flashTimer > 0) this.flashTimer = Math.max(0, this.flashTimer - dt);
      if (this.guardFlashTimer > 0) this.guardFlashTimer = Math.max(0, this.guardFlashTimer - dt);
      if (this.cancelFlashTimer > 0) this.cancelFlashTimer = Math.max(0, this.cancelFlashTimer - dt);
      if (this.hitVibrate > 0) this.hitVibrate = Math.max(0, this.hitVibrate - dt * 28);
      if (this.hpTrailDelay > 0) {
        this.hpTrailDelay = Math.max(0, this.hpTrailDelay - dt);
      } else if (this.hpTrail > this.hp) {
        this.hpTrail = Math.max(this.hp, this.hpTrail - this.maxHp * 0.72 * dt);
      } else if (this.hpTrail < this.hp) {
        this.hpTrail = this.hp;
      }
      if (this.staminaRegenDelay > 0) this.staminaRegenDelay = Math.max(0, this.staminaRegenDelay - dt);
      if (this.eyeGlowTimer > 0) this.eyeGlowTimer = Math.max(0, this.eyeGlowTimer - dt);
      if (this.cutInCooldown > 0) this.cutInCooldown = Math.max(0, this.cutInCooldown - dt);
      if (this.comboDisplayTimer > 0) {
        this.comboDisplayTimer = Math.max(0, this.comboDisplayTimer - dt);
        if (this.comboDisplayTimer === 0) this.comboDisplay = 0;
      }

      if (this.eyeGlowTimer > 0 && this.state !== "down") {
        const hScale = this.config.heightScale || 1;
        const crouch = this.state === "weave" ? 34 : this.currentMove === "dempsey" ? 20 : 0;
        const ex = this.x + this.facing * 16;
        const ey = this.y - 166 * hScale + crouch;
        this.eyeTrail.unshift({ x: ex, y: ey, life: 0.22 });
        if (this.eyeTrail.length > 10) this.eyeTrail.pop();
      }
      for (let i = this.eyeTrail.length - 1; i >= 0; i--) {
        this.eyeTrail[i].life -= dt;
        if (this.eyeTrail[i].life <= 0) this.eyeTrail.splice(i, 1);
      }

      if (
        this.state !== "down" &&
        this.state !== "hitstun" &&
        this.state !== "blockstun" &&
        this.state !== "weave"
      ) {
        this.facing = opponent.x >= this.x ? 1 : -1;
      }

      if (this.staminaRegenDelay <= 0 && this.state !== "attack" && this.state !== "down") {
        const rate = this.isGuarding() ? 11 : 26;
        this.stamina = Math.min(this.maxStamina, this.stamina + rate * dt);
      }

      this.recordFrameTick();

      if (this.state === "down") {
        this.vx *= Math.pow(0.05, dt);
        this.x += this.vx * dt;
        this.clampToRing();
        return;
      }

      if (this.state === "victory") {
        this.vx = 0;
        return;
      }

      if (this.state === "hitstun") {
        this.stateTimer -= dt;
        this.vx *= Math.pow(0.02, dt);
        this.x += this.vx * dt;
        this.clampToRing();
        if (this.stateTimer <= 0) {
          this.state = "idle";
          this.comboTaken = 0;
          this.vx = 0;
        }
        return;
      }

      if (this.state === "blockstun") {
        this.stateTimer -= dt;
        this.vx *= Math.pow(0.03, dt);
        this.x += this.vx * dt;
        this.clampToRing();
        if (this.stateTimer <= 0) {
          this.state = input && input.guard ? "guard" : "idle";
          this.vx = 0;
        }
        return;
      }

      if (this.state === "weave") {
        this.stateTimer -= dt;
        this.vx *= Math.pow(0.08, dt);
        this.x += this.vx * dt;
        this.clampToRing();
        if (this.stateTimer <= 0) {
          this.state = "idle";
          this.vx = 0;
        }
        return;
      }

      if (this.state === "attack") {
        // Check Hit-Confirm Cancel Windows! (e.g., Jab -> Liver -> Gazelle -> Dempsey!)
        if (input) {
          if (input.dempsey && this.spirit >= 100 && this.canCancelInto("dempsey")) {
            const fromMove = this.currentMove;
            if (this.startMove("dempsey", game, true)) {
              this.cancelFlashTimer = 0.16;
              Audio.playCancel();
              if (DebugLog) DebugLog.logEvent("CANCEL", { fighter: this.config.shortName, from: fromMove, to: "dempsey" });
              if (input.consume) input.consume("dempsey");
              return;
            }
          }
          if (input.attack && this.canCancelInto(input.attack)) {
            const fromMove = this.currentMove;
            if (this.startMove(input.attack, game, true)) {
              this.cancelFlashTimer = 0.14;
              Audio.playCancel();
              if (DebugLog) DebugLog.logEvent("CANCEL", { fighter: this.config.shortName, from: fromMove, to: input.attack });
              if (input.consume) input.consume("attack");
              return;
            }
          }
          if (input.weave && this.canCancelInto("weave")) {
            const fromMove = this.currentMove;
            const weaveDir = input.moveX !== 0 ? input.moveX : this.facing;
            if (this.startWeave(weaveDir, true)) {
              this.cancelFlashTimer = 0.12;
              Audio.playCancel();
              if (DebugLog) DebugLog.logEvent("CANCEL", { fighter: this.config.shortName, from: fromMove, to: "weave" });
              if (input.consume) input.consume("weave");
              return;
            }
          }
        }

        const move = MOVES[this.currentMove];
        this.moveTimer -= dt;

        if (this.movePhase === "startup") {
          this.vx *= Math.pow(0.05, dt);
          if (this.moveTimer <= 0) {
            this.movePhase = "active";
            this.moveTimer = move.active;
            this.vx = this.facing * move.lunge * 6;
          }
        } else if (this.movePhase === "active") {
          if (this.currentMove === "dempsey") {
            const dist = Math.abs(opponent.x - this.x);
            this.vx = dist > 78 ? this.facing * 230 : this.facing * 50;
            this.dempseyHitTimer -= dt;
            if (this.dempseyHitTimer <= 0) {
              this.dempseyHitTimer = move.multiHitInterval;
              this.dempseySwingSide *= -1;
              this.stats.thrown++;
              Audio.playWhoosh(1.1);
              this.tryApplyHit(opponent, move, game);
            }
          } else {
            this.vx *= Math.pow(0.04, dt);
            if (!this.moveHitApplied) {
              if (this.tryApplyHit(opponent, move, game)) {
                this.moveHitApplied = true;
              }
            }
          }

          if (this.moveTimer <= 0) {
            this.movePhase = "recovery";
            this.moveTimer = move.recovery;
          }
        } else if (this.movePhase === "recovery") {
          this.vx *= Math.pow(0.04, dt);
          if (this.moveTimer <= 0) {
            this.state = "idle";
            this.currentMove = null;
            this.movePhase = "none";
            this.moveConnectResult = null;
            this.vx = 0;
          }
        }

        this.x += this.vx * dt;
        this.resolveBodyCollision(opponent);
        this.clampToRing();
        return;
      }

      // Controllable states (idle / walk / guard)
      if (input) {
        if (input.dempsey && this.spirit >= 100) {
          if (this.startMove("dempsey", game)) {
            if (input.consume) input.consume("dempsey");
            return;
          }
        }
        if (input.weave) {
          const weaveDir = input.moveX !== 0 ? input.moveX : this.facing;
          if (this.startWeave(weaveDir)) {
            if (input.consume) input.consume("weave");
            return;
          }
        }
        if (input.attack) {
          if (this.startMove(input.attack, game)) {
            if (input.consume) input.consume("attack");
            return;
          }
        }
        if (input.guard) {
          this.state = "guard";
          this.vx *= Math.pow(0.001, dt);
        } else if (input.moveX !== 0) {
          this.state = "walk";
          const isForward = input.moveX === this.facing;
          this.walkDir = isForward ? 1 : -1;
          const backpedalFactor = isForward ? 1.0 : 0.78;
          const targetVx = input.moveX * this.config.speed * backpedalFactor;
          // Snappy 2-3 frame boxing footwork acceleration curve!
          const accelBlend = 1 - Math.exp(-26 * dt);
          this.vx += (targetVx - this.vx) * accelBlend;

          // Advance walk cycle phase & trigger subtle footstep dust/SFX on each step plant
          const cycleSpeed = isForward ? 11.5 : 10.2;
          this.walkCycle += dt * cycleSpeed;
          const halfStep = Math.floor(this.walkCycle / Math.PI);
          if (halfStep !== this.lastStepHalf) {
            this.lastStepHalf = halfStep;
            if (game && game.spawnFootDust) {
              const footOffset = (halfStep % 2 === 0 ? 22 : -22) * this.facing;
              game.spawnFootDust(this.x + footOffset, this.y + 4, -input.moveX);
            }
            if (this.isPlayer) {
              Audio.playStep(!isForward);
            }
          }
        } else {
          this.state = "idle";
          this.walkDir = 0;
          // Crisp grounded braking on ring canvas
          this.vx *= Math.pow(0.0005, dt);
          if (Math.abs(this.vx) < 4) this.vx = 0;
        }
      }

      this.x += this.vx * dt;
      this.resolveBodyCollision(opponent);
      this.clampToRing();
    }

    tryApplyHit(opponent, move, game) {
      if (opponent.state === "down") return false;
      const dx = (opponent.x - this.x) * this.facing;
      if (dx >= -10 && dx <= move.range) {
        opponent.takeHit(this, this.currentMove, game);
        return true;
      }
      return false;
    }

    resolveBodyCollision(opponent) {
      if (opponent.state === "down") return;
      const minSep = 70;
      const diff = this.x - opponent.x;
      const absDiff = Math.abs(diff);
      if (absDiff < minSep) {
        const push = (minSep - absDiff) * 0.5;
        const dir = diff >= 0 ? 1 : -1;
        this.x += dir * push;
        opponent.x -= dir * push;
      }
    }

    clampToRing() {
      if (this.x < RING.left) this.x = RING.left;
      if (this.x > RING.right) this.x = RING.right;
    }
  }

  return Fighter;
})();
