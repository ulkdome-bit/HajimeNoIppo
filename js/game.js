window.IppoGame = window.IppoGame || {};

window.IppoGame.Game = (function () {
  const { PLAYER_CONFIG, OPPONENTS } = window.IppoGame.Data;
  const Fighter = window.IppoGame.Fighter;
  const RivalAI = window.IppoGame.AI;
  const Renderer = window.IppoGame.Renderer;
  const Audio = window.IppoGame.Audio;
  const DebugLog = window.IppoGame.DebugLog;
  const Settings = window.IppoGame.Settings;

  class BoxingGame {
    constructor() {
      this.canvas = document.getElementById("game-canvas");
      this.ctx = this.canvas.getContext("2d");

      this.mode = "title";
      this.tournamentMode = true;
      this.difficulty = "normal"; // "normal" | "hard"
      this.boutIndex = 0;

      this.player = null;
      this.opponent = null;
      this.ai = null;

      this.round = 1;
      this.maxRounds = 3;
      this.roundTimer = 90;
      this.paused = false;
      this.time = 0;

      // Juice, Dynamic Camera & Slow-Mo FX
      this.hitstop = 0;
      this.shake = 0;
      this.timeScale = 1.0;
      this.slowMoTimer = 0;
      this.camera = {
        x: 550,
        y: 365,
        zoom: 1.0,
        punchZoom: 1.0,
        punchTimer: 0,
      };
      this.impactInvertTimer = 0;
      this.speedLinesTimer = 0;
      this.speedLinesColor = "#0f0f13";
      this.particles = [];
      this.impactStars = [];
      this.popups = [];
      this.banner = { text: "", color: "#d92626", timer: 0 };
      this.cutIn = { config: null, jpTitle: "", enTitle: "", timer: 0, maxTimer: 0.7 };

      // Knockdown count state
      this.downState = {
        active: false,
        fighter: null,
        count: 0,
        countTimer: 0,
        aiRiseAt: 5,
      };

      // Input state + 8-frame (~133ms) timed input buffer!
      this.keys = {};
      this.INPUT_BUFFER_WINDOW = 8 / 60;
      this.buffered = {
        attack: null,
        attackTimer: 0,
        weave: false,
        weaveTimer: 0,
        dempsey: false,
        dempseyTimer: 0,
      };

      // Live Training / Frame Data Meter & Settings binding state
      this.showFrameData = false;
      this.lastFrameData = null;
      this.listeningBind = null; // { mode: "key" | "pad", actionId }
      this.padState = null;
      this.menuFocusIndex = 0;
      this.activeOverlayName = "title";

      this.bindUI();
      this.bindKeyboard();
      this.refreshControlsBar();
      this.setupPreviewFighters();

      this.lastFrame = performance.now();
      requestAnimationFrame((ts) => this.loop(ts));
    }

    setupPreviewFighters() {
      this.player = new Fighter(PLAYER_CONFIG, 380, 1, true);
      this.opponent = new Fighter(OPPONENTS[0], 720, -1, false);
    }

    bindUI() {
      this.overlays = {
        title: document.getElementById("overlay-title"),
        select: document.getElementById("overlay-select"),
        intro: document.getElementById("overlay-intro"),
        result: document.getElementById("overlay-result"),
        help: document.getElementById("overlay-help"),
        log: document.getElementById("overlay-log"),
        pause: document.getElementById("overlay-pause"),
        settings: document.getElementById("overlay-settings"),
      };

      document.querySelectorAll(".diff-btn").forEach((btn) => {
        btn.addEventListener("click", () => {
          this.difficulty = btn.dataset.diff === "hard" ? "hard" : "normal";
          document.querySelectorAll(".diff-btn").forEach((b) => {
            b.classList.toggle("active", b.dataset.diff === this.difficulty);
          });
        });
      });

      document.getElementById("btn-start-tournament").addEventListener("click", () => {
        this.tournamentMode = true;
        this.boutIndex = 0;
        this.showIntro();
      });

      document.getElementById("btn-select-bout").addEventListener("click", () => {
        this.showOverlay("select");
      });

      document.getElementById("btn-back-title").addEventListener("click", () => {
        this.showOverlay("title");
      });

      document.querySelectorAll(".fighter-card").forEach((btn) => {
        btn.addEventListener("click", () => {
          this.tournamentMode = false;
          this.boutIndex = Number(btn.dataset.bout) || 0;
          this.showIntro();
        });
      });

      document.getElementById("btn-begin-fight").addEventListener("click", () => {
        this.startBout();
      });

      document.getElementById("btn-next-bout").addEventListener("click", () => {
        this.boutIndex++;
        if (this.boutIndex >= OPPONENTS.length) {
          this.showOverlay("title");
        } else {
          this.showIntro();
        }
      });

      document.getElementById("btn-rematch").addEventListener("click", () => {
        this.startBout();
      });

      document.getElementById("btn-menu").addEventListener("click", () => {
        this.mode = "title";
        this.showOverlay("title");
      });

      const fdBtn = document.getElementById("btn-framedata");
      if (fdBtn) {
        fdBtn.addEventListener("click", () => {
          this.showFrameData = !this.showFrameData;
          fdBtn.textContent = this.showFrameData ? "FRAMES: ON" : "FRAMES: OFF";
        });
      }

      const muteBtn = document.getElementById("btn-mute");
      muteBtn.addEventListener("click", () => {
        const isMuted = Audio.toggleMute();
        muteBtn.textContent = isMuted ? "SFX: OFF" : "SFX: ON";
      });

      document.getElementById("btn-help").addEventListener("click", () => {
        this.paused = true;
        this.overlays.help.classList.add("visible");
      });

      document.getElementById("btn-close-help").addEventListener("click", () => {
        this.overlays.help.classList.remove("visible");
        this.paused = false;
      });

      // Match Debug Log Viewer controls
      this.logFrameIndex = 0;
      const openLog = () => this.openMatchLogViewer();
      const debugBtn = document.getElementById("btn-debuglog");
      if (debugBtn) debugBtn.addEventListener("click", openLog);
      const reviewBtn = document.getElementById("btn-review-log");
      if (reviewBtn) reviewBtn.addEventListener("click", openLog);

      document.getElementById("btn-close-log").addEventListener("click", () => {
        this.overlays.log.classList.remove("visible");
        if (this.mode === "fighting") this.paused = false;
      });

      document.getElementById("btn-log-export").addEventListener("click", () => {
        if (DebugLog) DebugLog.exportJSON();
      });

      document.getElementById("log-scrubber").addEventListener("input", (e) => {
        this.setLogFrame(Number(e.target.value) || 0);
      });

      document.getElementById("btn-log-prev10").addEventListener("click", () => this.setLogFrame(this.logFrameIndex - 10));
      document.getElementById("btn-log-prev1").addEventListener("click", () => this.setLogFrame(this.logFrameIndex - 1));
      document.getElementById("btn-log-next1").addEventListener("click", () => this.setLogFrame(this.logFrameIndex + 1));
      document.getElementById("btn-log-next10").addEventListener("click", () => this.setLogFrame(this.logFrameIndex + 10));
      document.getElementById("btn-log-prevev").addEventListener("click", () => this.jumpLogEvent(-1));
      document.getElementById("btn-log-nextev").addEventListener("click", () => this.jumpLogEvent(1));

      // Pause Modal controls (mid-match Resume / Restart / Settings / Main Menu)
      document.getElementById("btn-pause-resume").addEventListener("click", () => {
        this.setPaused(false);
      });
      document.getElementById("btn-pause-rematch").addEventListener("click", () => {
        this.setPaused(false);
        this.startBout();
      });
      document.getElementById("btn-pause-settings").addEventListener("click", () => {
        this.openSettingsModal();
      });
      document.getElementById("btn-pause-menu").addEventListener("click", () => {
        this.returnToMainMenu();
      });

      // Settings Modal controls
      const openSettings = () => this.openSettingsModal();
      const closeSettings = () => {
        this.listeningBind = null;
        this.overlays.settings.classList.remove("visible");
        if (this.mode === "fighting" && !this.overlays.pause.classList.contains("visible")) {
          this.paused = false;
        }
      };
      const settingsBtn = document.getElementById("btn-settings");
      if (settingsBtn) settingsBtn.addEventListener("click", openSettings);
      const titleSettingsBtn = document.getElementById("btn-title-settings");
      if (titleSettingsBtn) titleSettingsBtn.addEventListener("click", openSettings);
      document.getElementById("btn-close-settings").addEventListener("click", closeSettings);
      document.getElementById("btn-save-settings").addEventListener("click", closeSettings);

      document.getElementById("btn-disp-windowed").addEventListener("click", () => {
        if (Settings) Settings.applyDisplayMode("windowed");
        this.renderSettingsModal();
      });
      document.getElementById("btn-disp-fullscreen").addEventListener("click", () => {
        if (Settings) Settings.applyDisplayMode("fullscreen");
        this.renderSettingsModal();
      });
      document.getElementById("btn-disp-minimize").addEventListener("click", () => {
        if (Settings) Settings.minimizeWindow();
      });
      document.getElementById("btn-disp-exit").addEventListener("click", () => {
        if (Settings) Settings.exitApp();
      });
      document.getElementById("btn-reset-settings").addEventListener("click", () => {
        this.listeningBind = null;
        if (Settings) Settings.resetDefaults();
        this.renderSettingsModal();
        this.refreshControlsBar();
      });
    }

    setPaused(paused) {
      if (this.mode !== "fighting") return;
      this.paused = paused;
      if (paused) {
        this.overlays.pause.classList.add("visible");
      } else {
        this.overlays.pause.classList.remove("visible");
      }
    }

    returnToMainMenu() {
      this.paused = false;
      this.downState.active = false;
      this.clearInputBuffer();
      this.mode = "title";
      this.setupPreviewFighters();
      this.showOverlay("title");
    }

    openSettingsModal() {
      if (this.mode === "fighting") this.paused = true;
      this.listeningBind = null;
      this.renderSettingsModal();
      this.overlays.settings.classList.add("visible");
    }

    renderSettingsModal() {
      if (!Settings) return;
      const cfg = Settings.get();
      const winBtn = document.getElementById("btn-disp-windowed");
      const fsBtn = document.getElementById("btn-disp-fullscreen");
      if (winBtn) winBtn.classList.toggle("active", cfg.displayMode !== "fullscreen");
      if (fsBtn) fsBtn.classList.toggle("active", cfg.displayMode === "fullscreen");

      const minBtn = document.getElementById("btn-disp-minimize");
      if (minBtn) {
        minBtn.style.display = Settings.isDesktopApp() ? "inline-block" : "none";
      }

      const padStatus = document.getElementById("settings-pad-status");
      if (padStatus) {
        const padName = Settings.getConnectedPadName();
        if (padName) {
          padStatus.textContent = `Controller Connected: ${padName}`;
          padStatus.classList.add("connected");
        } else {
          padStatus.textContent = "Controller: None detected (connect Xbox/PS/USB pad & press any button)";
          padStatus.classList.remove("connected");
        }
      }

      const table = document.getElementById("settings-binds-table");
      if (!table) return;
      let html = `
        <div class="binds-head">ACTION</div>
        <div class="binds-head">KEYBOARD</div>
        <div class="binds-head">CONTROLLER</div>
      `;
      Settings.ACTIONS.forEach((act) => {
        const kListening = this.listeningBind && this.listeningBind.mode === "key" && this.listeningBind.actionId === act.id;
        const pListening = this.listeningBind && this.listeningBind.mode === "pad" && this.listeningBind.actionId === act.id;
        const kLabel = kListening ? "PRESS A KEY..." : Settings.formatKeyCode(cfg.keys[act.id]);
        const pLabel = pListening ? "PRESS BUTTON..." : Settings.formatPadButton(cfg.pad[act.id]);
        html += `
          <div class="bind-action-label">${act.label}</div>
          <button class="bind-btn ${kListening ? "listening" : ""}" data-bind-mode="key" data-bind-action="${act.id}">${kLabel}</button>
          <button class="bind-btn ${pListening ? "listening" : ""}" data-bind-mode="pad" data-bind-action="${act.id}">${pLabel}</button>
        `;
      });
      table.innerHTML = html;

      table.querySelectorAll(".bind-btn").forEach((btn) => {
        btn.addEventListener("click", () => {
          this.listeningBind = {
            mode: btn.dataset.bindMode,
            actionId: btn.dataset.bindAction,
          };
          this.renderSettingsModal();
        });
      });
    }

    refreshControlsBar() {
      if (!Settings) return;
      const k = Settings.get().keys;
      const f = Settings.formatKeyCode;
      const bar = document.getElementById("controls-bar");
      if (!bar) return;
      bar.innerHTML = `
        <span><kbd>${f(k.left)}</kbd><kbd>${f(k.right)}</kbd> Move</span>
        <span><kbd>${f(k.guard)}</kbd> Guard</span>
        <span><kbd>${f(k.weave)}</kbd> Weave</span>
        <span><kbd>${f(k.jab)}</kbd> Jab</span>
        <span><kbd>${f(k.liver)}</kbd> Liver Blow</span>
        <span><kbd>${f(k.gazelle)}</kbd> Gazelle Punch</span>
        <span class="special-hint"><kbd>${f(k.dempsey)}</kbd> Dempsey Roll (100% Spirit)</span>
      `;
    }

    openMatchLogViewer() {
      if (this.mode === "fighting") this.paused = true;
      const match = DebugLog ? DebugLog.getLatestMatch() : null;
      const metaEl = document.getElementById("log-meta");
      const scrubber = document.getElementById("log-scrubber");
      const viewEl = document.getElementById("log-frame-view");

      if (!match || match.frames.length === 0) {
        metaEl.textContent = "No match recorded yet — start a bout to capture per-frame telemetry.";
        scrubber.max = 0;
        scrubber.value = 0;
        viewEl.textContent = "Waiting for match data...";
      } else {
        const res = match.result ? `${match.result.winner} (${match.result.reason})` : "IN PROGRESS";
        metaEl.textContent =
          `${match.player} vs ${match.opponent} [${match.difficulty.toUpperCase()}] • ` +
          `${match.totalFrames} frames • ${match.eventFrames.length} event frames • Result: ${res}`;
        scrubber.max = match.frames.length - 1;
        this.setLogFrame(match.eventFrames.length > 0 ? match.eventFrames[0] : 0);
      }

      this.overlays.log.classList.add("visible");
    }

    setLogFrame(idx) {
      const match = DebugLog ? DebugLog.getLatestMatch() : null;
      if (!match || match.frames.length === 0) return;
      const clamped = Math.max(0, Math.min(match.frames.length - 1, idx));
      this.logFrameIndex = clamped;
      document.getElementById("log-scrubber").value = clamped;

      const fr = match.frames[clamped];
      const evHtml = fr.ev
        ? fr.ev
            .map((e) => `<span class="log-ev-badge">${e.type}</span>${JSON.stringify(e)}`)
            .join("\n")
        : "(no discrete events on this frame)";

      const viewEl = document.getElementById("log-frame-view");
      viewEl.innerHTML =
        `FRAME #${fr.f} / ${match.frames.length - 1}   |   t=${fr.t}s   |   ROUND ${fr.r} (${fr.rt}s)   |   DIST=${fr.dist}px   |   HITSTOP=${fr.hs}F   |   DOWN=${fr.dn ?? "no"}\n` +
        `────────────────────────────────────────────────────────────────────────────────\n` +
        `EVENTS:\n${evHtml}\n` +
        `────────────────────────────────────────────────────────────────────────────────\n` +
        `IPPO  (P1): x=${fr.p.x} vx=${fr.p.vx} | HP=${fr.p.hp} ST=${fr.p.st} SP=${fr.p.sp}% KD=${fr.p.kd}\n` +
        `            state=${fr.p.st8} move=${fr.p.mv ?? "-"} phase=${fr.p.ph ?? "-"} moveRem=${fr.p.mF}F stateRem=${fr.p.sF}F invuln=${fr.p.inv}\n` +
        `            input=${JSON.stringify(fr.p.in || {})}  buffer=${JSON.stringify(fr.buf)}\n` +
        `────────────────────────────────────────────────────────────────────────────────\n` +
        `RIVAL (AI): x=${fr.o.x} vx=${fr.o.vx} | HP=${fr.o.hp} ST=${fr.o.st} KD=${fr.o.kd}\n` +
        `            state=${fr.o.st8} move=${fr.o.mv ?? "-"} phase=${fr.o.ph ?? "-"} moveRem=${fr.o.mF}F stateRem=${fr.o.sF}F invuln=${fr.o.inv}\n` +
        `            aiInput=${JSON.stringify(fr.o.in || {})}  aiState=${JSON.stringify(fr.o.ai || {})}`;
    }

    jumpLogEvent(dir) {
      const match = DebugLog ? DebugLog.getLatestMatch() : null;
      if (!match || match.eventFrames.length === 0) return;
      const evs = match.eventFrames;
      if (dir > 0) {
        const next = evs.find((f) => f > this.logFrameIndex);
        this.setLogFrame(next !== undefined ? next : evs[0]);
      } else {
        let prev = evs[evs.length - 1];
        for (let i = evs.length - 1; i >= 0; i--) {
          if (evs[i] < this.logFrameIndex) {
            prev = evs[i];
            break;
          }
        }
        this.setLogFrame(prev);
      }
    }

    showOverlay(name) {
      Object.values(this.overlays).forEach((el) => el.classList.remove("visible"));
      if (name && this.overlays[name]) {
        this.overlays[name].classList.add("visible");
      }
    }

    showIntro() {
      const opp = OPPONENTS[this.boutIndex];
      this.mode = "intro";
      const diffSuffix = this.difficulty === "hard" ? " • HARD MODE" : "";
      document.getElementById("intro-bout-label").textContent = `BOUT ${opp.boutNumber} OF ${OPPONENTS.length}${diffSuffix}`;
      document.getElementById("intro-opp-name").textContent = opp.name;
      document.getElementById("intro-opp-style").textContent = opp.style;
      document.getElementById("intro-quote").textContent = opp.quote;

      const oppPortrait = document.getElementById("intro-opp-portrait");
      if (oppPortrait) {
        oppPortrait.src = opp.portrait;
        oppPortrait.alt = opp.name;
      }

      this.player = new Fighter(PLAYER_CONFIG, 360, 1, true);
      this.opponent = new Fighter(opp, 740, -1, false);
      this.showOverlay("intro");
    }

    startBout() {
      const baseOpp = OPPONENTS[this.boutIndex];
      const opp =
        this.difficulty === "hard"
          ? {
              ...baseOpp,
              maxHp: Math.round(baseOpp.maxHp * 1.22),
              maxStamina: Math.round(baseOpp.maxStamina * 1.15),
              speed: Math.round(baseOpp.speed * 1.08),
            }
          : baseOpp;

      this.player = new Fighter(PLAYER_CONFIG, 340, 1, true);
      this.opponent = new Fighter(opp, 760, -1, false);
      this.ai = new RivalAI(opp.id, opp.aiProfile, this.difficulty);

      this.round = 1;
      this.roundTimer = 90;
      this.paused = false;
      this.hitstop = 0;
      this.shake = 0;
      this.timeScale = 1.0;
      this.slowMoTimer = 0;
      this.camera = { x: 550, y: 365, zoom: 1.0, punchZoom: 1.0, punchTimer: 0 };
      this.particles = [];
      this.impactStars = [];
      this.popups = [];
      this.cutIn.timer = 0;
      this.downState.active = false;

      this.mode = "fighting";
      this.clearInputBuffer();
      if (DebugLog) {
        DebugLog.startMatch({
          difficulty: this.difficulty,
          tournamentMode: this.tournamentMode,
          playerName: PLAYER_CONFIG.name,
          opponentName: opp.name,
          opponentId: opp.id,
        });
        DebugLog.logEvent("BOUT_START", { round: 1, opponent: opp.shortName, difficulty: this.difficulty });
      }
      this.showOverlay(null);
      Audio.playBell(2);
      this.triggerBanner("ROUND 1 — FIGHT!", "#d92626", 1.3);
    }

    bindKeyboard() {
      window.addEventListener("keydown", (e) => {
        const code = e.code;

        // Rebind capture when Settings modal is listening for a keyboard key
        if (this.listeningBind && this.listeningBind.mode === "key") {
          e.preventDefault();
          if (code !== "Escape" && Settings) {
            Settings.setKeyBind(this.listeningBind.actionId, code);
          }
          this.listeningBind = null;
          this.renderSettingsModal();
          this.refreshControlsBar();
          return;
        }

        if (code === "F11") {
          e.preventDefault();
          if (Settings) {
            const next = Settings.get().displayMode === "fullscreen" ? "windowed" : "fullscreen";
            Settings.applyDisplayMode(next);
            if (this.overlays.settings.classList.contains("visible")) {
              this.renderSettingsModal();
            }
          }
          return;
        }

        if (["Space", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(code)) {
          e.preventDefault();
        }

        const k = Settings ? Settings.get().keys : {
          left: "KeyA", right: "KeyD", guard: "KeyS", weave: "Space",
          jab: "KeyJ", liver: "KeyK", gazelle: "KeyL", dempsey: "KeyU", pause: "KeyP",
        };

        if ((code === k.pause || code === "Escape") && this.mode === "fighting") {
          // If Settings/Log/Help is open, close it first; otherwise toggle Pause Menu
          if (this.overlays.settings.classList.contains("visible")) {
            document.getElementById("btn-close-settings").click();
          } else if (this.overlays.log.classList.contains("visible")) {
            document.getElementById("btn-close-log").click();
          } else if (this.overlays.help.classList.contains("visible")) {
            document.getElementById("btn-close-help").click();
          } else {
            this.setPaused(!this.paused);
          }
          return;
        }

        if (code === "KeyF") {
          this.showFrameData = !this.showFrameData;
          const fdBtn = document.getElementById("btn-framedata");
          if (fdBtn) fdBtn.textContent = this.showFrameData ? "FRAMES: ON" : "FRAMES: OFF";
          return;
        }

        const wasDown = this.keys[code];
        this.keys[code] = true;

        if (this.mode !== "fighting" || this.paused) return;

        if (this.downState.active) {
          if (this.downState.fighter === this.player && !wasDown) {
            if (code === k.weave || code === k.jab || code === k.liver || code === "Space" || code === "ArrowUp" || code === "KeyW") {
              this.mashGetUp();
            }
          }
          return;
        }

        if (!wasDown) {
          if (code === k.jab) {
            this.buffered.attack = "jab";
            this.buffered.attackTimer = this.INPUT_BUFFER_WINDOW;
          }
          if (code === k.liver) {
            this.buffered.attack = "liver";
            this.buffered.attackTimer = this.INPUT_BUFFER_WINDOW;
          }
          if (code === k.gazelle) {
            this.buffered.attack = "gazelle";
            this.buffered.attackTimer = this.INPUT_BUFFER_WINDOW;
          }
          if (code === k.dempsey || (k.dempsey === "KeyU" && code === "KeyE")) {
            this.buffered.dempsey = true;
            this.buffered.dempseyTimer = this.INPUT_BUFFER_WINDOW;
          }
          if (code === k.weave || (k.weave === "Space" && (code === "KeyW" || code === "ArrowUp"))) {
            this.buffered.weave = true;
            this.buffered.weaveTimer = this.INPUT_BUFFER_WINDOW;
          }
        }
      });

      window.addEventListener("keyup", (e) => {
        this.keys[e.code] = false;
      });
    }

    mashGetUp() {
      if (this.player.knockdowns < 3) {
        const step = this.player.knockdowns === 1 ? 14 : 10;
        this.player.downRecoverProgress = Math.min(100, this.player.downRecoverProgress + step);
        this.addShake(2);
        if (this.player.downRecoverProgress >= 100) {
          this.riseFromDown(this.player);
        }
      }
    }

    getActiveOverlayEl() {
      // Check modals in top-most priority order
      const order = ["settings", "log", "help", "pause", "result", "intro", "select", "title"];
      for (const name of order) {
        const el = this.overlays[name];
        if (el && el.classList.contains("visible")) {
          return { name, el };
        }
      }
      return null;
    }

    getOverlayButtons(el) {
      return Array.from(el.querySelectorAll("button")).filter((btn) => {
        const style = window.getComputedStyle(btn);
        return style.display !== "none" && style.visibility !== "hidden" && !btn.disabled;
      });
    }

    updateMenuFocusHighlight(active) {
      document.querySelectorAll(".pad-focus").forEach((el) => el.classList.remove("pad-focus"));
      if (!active) return;
      const btns = this.getOverlayButtons(active.el);
      if (btns.length === 0) return;
      if (this.activeOverlayName !== active.name) {
        this.activeOverlayName = active.name;
        // Default focus to primary action button if present (e.g., START TOURNAMENT / STEP INTO THE RING)
        const primaryIdx = btns.findIndex((b) => b.classList.contains("primary-btn"));
        this.menuFocusIndex = primaryIdx >= 0 ? primaryIdx : 0;
      }
      this.menuFocusIndex = ((this.menuFocusIndex % btns.length) + btns.length) % btns.length;
      const focused = btns[this.menuFocusIndex];
      focused.classList.add("pad-focus");
      focused.scrollIntoView({ block: "nearest" });
    }

    handleGamepadFrame() {
      if (!Settings) return;
      const pad = Settings.pollGamepad();
      this.padState = pad;

      const activeOverlay = this.getActiveOverlayEl();

      // Update controller status if Settings modal is open
      if (activeOverlay && activeOverlay.name === "settings") {
        const padStatus = document.getElementById("settings-pad-status");
        if (padStatus) {
          const padName = Settings.getConnectedPadName();
          if (padName) {
            padStatus.textContent = `Controller Connected: ${padName}`;
            padStatus.classList.add("connected");
          }
        }
        // Rebind capture for controller button!
        if (this.listeningBind && this.listeningBind.mode === "pad" && pad && pad.justPressedIdx.length > 0) {
          Settings.setPadBind(this.listeningBind.actionId, pad.justPressedIdx[0]);
          this.listeningBind = null;
          this.renderSettingsModal();
          return;
        }
      }

      if (!pad) return;

      // Full Controller Navigation whenever any menu/modal overlay is visible!
      if (activeOverlay) {
        this.updateMenuFocusHighlight(activeOverlay);
        const btns = this.getOverlayButtons(activeOverlay.el);
        const step = pad.navY !== 0 ? pad.navY : pad.navX;
        if (step !== 0 && btns.length > 0) {
          this.menuFocusIndex = (this.menuFocusIndex + step + btns.length) % btns.length;
          this.updateMenuFocusHighlight(activeOverlay);
          Audio.playStep(false);
          return;
        }
        if (pad.menuConfirm && btns.length > 0) {
          const target = btns[this.menuFocusIndex];
          if (target) target.click();
          return;
        }
        if (pad.menuBack) {
          if (activeOverlay.name === "settings") {
            document.getElementById("btn-close-settings").click();
          } else if (activeOverlay.name === "help") {
            document.getElementById("btn-close-help").click();
          } else if (activeOverlay.name === "log") {
            document.getElementById("btn-close-log").click();
          } else if (activeOverlay.name === "pause") {
            this.setPaused(false);
          } else if (activeOverlay.name === "select") {
            document.getElementById("btn-back-title").click();
          } else if (activeOverlay.name === "intro") {
            this.mode = "title";
            this.showOverlay("title");
          } else if (activeOverlay.name === "result") {
            document.getElementById("btn-menu").click();
          }
          return;
        }
        return;
      }

      // Clear menu highlight during active ring combat
      if (this.activeOverlayName !== null) {
        this.activeOverlayName = null;
        document.querySelectorAll(".pad-focus").forEach((el) => el.classList.remove("pad-focus"));
      }

      if (pad.justPressed.pause && this.mode === "fighting") {
        this.setPaused(!this.paused);
        return;
      }

      if (this.mode !== "fighting" || this.paused) return;

      if (this.downState.active) {
        if (this.downState.fighter === this.player && pad.justPressedIdx.length > 0) {
          this.mashGetUp();
        }
        return;
      }

      if (pad.justPressed.jab) {
        this.buffered.attack = "jab";
        this.buffered.attackTimer = this.INPUT_BUFFER_WINDOW;
      }
      if (pad.justPressed.liver) {
        this.buffered.attack = "liver";
        this.buffered.attackTimer = this.INPUT_BUFFER_WINDOW;
      }
      if (pad.justPressed.gazelle) {
        this.buffered.attack = "gazelle";
        this.buffered.attackTimer = this.INPUT_BUFFER_WINDOW;
      }
      if (pad.justPressed.dempsey) {
        this.buffered.dempsey = true;
        this.buffered.dempseyTimer = this.INPUT_BUFFER_WINDOW;
      }
      if (pad.justPressed.weave) {
        this.buffered.weave = true;
        this.buffered.weaveTimer = this.INPUT_BUFFER_WINDOW;
      }
    }

    clearInputBuffer() {
      this.buffered.attack = null;
      this.buffered.attackTimer = 0;
      this.buffered.weave = false;
      this.buffered.weaveTimer = 0;
      this.buffered.dempsey = false;
      this.buffered.dempseyTimer = 0;
    }

    decayInputBuffer(dt) {
      if (this.buffered.attackTimer > 0) {
        this.buffered.attackTimer = Math.max(0, this.buffered.attackTimer - dt);
        if (this.buffered.attackTimer === 0) this.buffered.attack = null;
      }
      if (this.buffered.weaveTimer > 0) {
        this.buffered.weaveTimer = Math.max(0, this.buffered.weaveTimer - dt);
        if (this.buffered.weaveTimer === 0) this.buffered.weave = false;
      }
      if (this.buffered.dempseyTimer > 0) {
        this.buffered.dempseyTimer = Math.max(0, this.buffered.dempseyTimer - dt);
        if (this.buffered.dempseyTimer === 0) this.buffered.dempsey = false;
      }
    }

    getPlayerInput() {
      const k = Settings ? Settings.get().keys : { left: "KeyA", right: "KeyD", guard: "KeyS" };
      let moveX = 0;
      if (this.keys[k.left] || this.keys["ArrowLeft"]) moveX -= 1;
      if (this.keys[k.right] || this.keys["ArrowRight"]) moveX += 1;
      if (this.padState && this.padState.moveX !== 0) {
        moveX = this.padState.moveX;
      }

      const guard = Boolean(
        this.keys[k.guard] ||
          this.keys["ArrowDown"] ||
          (this.padState && this.padState.guard)
      );

      const buffered = this.buffered;
      return {
        moveX,
        guard,
        weave: buffered.weave,
        attack: buffered.attack,
        dempsey: buffered.dempsey,
        consume(kind) {
          if (kind === "attack") {
            buffered.attack = null;
            buffered.attackTimer = 0;
          } else if (kind === "weave") {
            buffered.weave = false;
            buffered.weaveTimer = 0;
          } else if (kind === "dempsey") {
            buffered.dempsey = false;
            buffered.dempseyTimer = 0;
          }
        },
      };
    }

    recordFrameData(move, outcome, advantageF) {
      this.lastFrameData = {
        name: move.name,
        startupF: move.startupF,
        activeF: move.activeF,
        recoveryF: move.recoveryF,
        outcome,
        advantageF,
      };
    }

    onFighterDown(fighter) {
      this.clearInputBuffer();
      if (DebugLog) {
        DebugLog.logEvent("DOWN", { fighter: fighter.config.shortName, knockdowns: fighter.knockdowns });
      }
      this.downState.active = true;
      this.downState.fighter = fighter;
      this.downState.count = 0;
      this.downState.countTimer = 0.85;
      if (this.difficulty === "hard") {
        this.downState.aiRiseAt = fighter.knockdowns === 1 ? 4 : 7;
      } else {
        this.downState.aiRiseAt = fighter.knockdowns === 1 ? 5 : 8;
      }
      this.triggerBanner("DOWN!!", "#d92626", 1.0);
    }

    riseFromDown(fighter) {
      this.clearInputBuffer();
      if (DebugLog) {
        DebugLog.logEvent("RISE", { fighter: fighter.config.shortName, atCount: this.downState.count });
      }
      this.downState.active = false;
      this.downState.fighter = null;
      fighter.state = "idle";
      const isHardRival = !fighter.isPlayer && this.difficulty === "hard";
      const hpRatio = fighter.knockdowns === 1
        ? (isHardRival ? 0.65 : 0.55)
        : (isHardRival ? 0.45 : 0.35);
      fighter.hp = Math.round(fighter.maxHp * hpRatio);
      fighter.hpTrail = fighter.hp;
      fighter.hpTrailDelay = 0;
      fighter.stamina = fighter.maxStamina * 0.7;
      fighter.invulnTimer = 0.7;
      this.triggerBanner("FIGHT ON!", "#f59e0b", 0.9);
    }

    endBout(playerWon, reason) {
      this.clearInputBuffer();
      if (DebugLog) {
        DebugLog.logEvent("BOUT_END", {
          winner: playerWon ? this.player.config.shortName : this.opponent.config.shortName,
          reason,
          round: this.round,
        });
        DebugLog.recordFrame(this, null, null);
        DebugLog.endMatch({
          winner: playerWon ? this.player.config.name : this.opponent.config.name,
          playerWon,
          reason,
          round: this.round,
          playerStats: { ...this.player.stats },
        });
      }
      this.mode = "result";
      this.downState.active = false;
      Audio.playBell(3);

      const winner = playerWon ? this.player : this.opponent;
      winner.state = "victory";

      const isChampion = playerWon && this.tournamentMode && this.boutIndex === OPPONENTS.length - 1;

      document.getElementById("result-badge").textContent = isChampion
        ? "EAST JAPAN ROOKIE KING!"
        : playerWon
        ? reason
        : "DEFEAT";

      document.getElementById("result-title").textContent = isChampion
        ? "TOURNAMENT CHAMPION!"
        : playerWon
        ? "WINNER: IPPO!"
        : `WINNER: ${this.opponent.config.shortName}`;

      document.getElementById("result-subtitle").textContent = isChampion
        ? "You defeated Miyata, Mashiba, and Sendo to claim Korakuen Hall!"
        : playerWon
        ? `Defeated ${this.opponent.config.name} in Round ${this.round}!`
        : `${this.opponent.config.name} won by ${reason}. Get back up and try again!`;

      const acc =
        this.player.stats.thrown > 0
          ? Math.round((this.player.stats.landed / this.player.stats.thrown) * 100)
          : 0;

      document.getElementById("result-stats").innerHTML = `
        <div class="stat-pill"><span>PUNCHES LANDED</span><strong>${this.player.stats.landed}</strong></div>
        <div class="stat-pill"><span>ACCURACY</span><strong>${acc}%</strong></div>
        <div class="stat-pill"><span>MAX COMBO</span><strong>${Math.max(1, this.player.stats.maxCombo)} HIT</strong></div>
        <div class="stat-pill"><span>COUNTERS / PUNISH</span><strong>${this.player.stats.counters} / ${this.player.stats.punishes}</strong></div>
      `;

      const nextBtn = document.getElementById("btn-next-bout");
      if (playerWon && this.tournamentMode && this.boutIndex < OPPONENTS.length - 1) {
        nextBtn.style.display = "inline-block";
        nextBtn.textContent = `NEXT: ${OPPONENTS[this.boutIndex + 1].shortName}`;
      } else {
        nextBtn.style.display = "none";
      }

      setTimeout(() => {
        if (this.mode === "result") {
          this.showOverlay("result");
        }
      }, 900);
    }

    // Visual FX helpers
    addHitstop(duration) {
      this.hitstop = Math.max(this.hitstop, duration);
    }

    addShake(amount) {
      this.shake = Math.max(this.shake, amount);
    }

    triggerCameraPunch(zoom = 1.12, duration = 0.35) {
      this.camera.punchZoom = Math.max(this.camera.punchZoom, zoom);
      this.camera.punchTimer = Math.max(this.camera.punchTimer, duration);
    }

    triggerSlowMo(scale = 0.25, duration = 0.5) {
      this.timeScale = Math.min(this.timeScale, scale);
      this.slowMoTimer = Math.max(this.slowMoTimer, duration);
    }

    updateCamera(realDt) {
      if (!this.player || !this.opponent) return;
      const midX = (this.player.x + this.opponent.x) * 0.5;
      const dist = Math.abs(this.opponent.x - this.player.x);

      // Subtle pocket zoom (1.06x when infighting, 1.0x at range) + dramatic punch zoom!
      let baseZoom = dist < 150 ? 1.06 : dist < 240 ? 1.03 : 1.0;
      if (this.camera.punchTimer > 0) {
        this.camera.punchTimer = Math.max(0, this.camera.punchTimer - realDt);
        baseZoom = Math.max(baseZoom, this.camera.punchZoom);
        if (this.camera.punchTimer === 0) {
          this.camera.punchZoom = 1.0;
        }
      }

      const blend = 1 - Math.exp(-8 * realDt);
      this.camera.zoom += (baseZoom - this.camera.zoom) * blend;

      // Clamp camera X so ring borders never reveal empty canvas outside 0..1100
      const halfViewW = 550 / this.camera.zoom;
      const minCamX = halfViewW;
      const maxCamX = 1100 - halfViewW;
      const targetX = Math.max(minCamX, Math.min(maxCamX, midX));
      this.camera.x += (targetX - this.camera.x) * blend;
    }

    triggerImpactInvert(duration) {
      this.impactInvertTimer = Math.max(this.impactInvertTimer, duration);
    }

    triggerSpeedLines(duration, color) {
      this.speedLinesTimer = Math.max(this.speedLinesTimer, duration);
      this.speedLinesColor = color || "#0f0f13";
    }

    triggerBanner(text, color, duration) {
      this.banner.text = text;
      this.banner.color = color || "#d92626";
      this.banner.timer = duration || 1.0;
    }

    triggerCutIn(config, jpTitle, enTitle, duration = 0.72) {
      this.cutIn.config = config;
      this.cutIn.jpTitle = jpTitle;
      this.cutIn.enTitle = enTitle;
      this.cutIn.timer = duration;
      this.cutIn.maxTimer = duration;
      this.addHitstop(0.22);
    }

    spawnFootDust(x, y, dir) {
      for (let i = 0; i < 3; i++) {
        this.particles.push({
          x: x + (Math.random() - 0.5) * 10,
          y: y - 2,
          vx: dir * (35 + Math.random() * 55),
          vy: -(25 + Math.random() * 40),
          size: 2.2 + Math.random() * 2.2,
          color: "#e8e0ce",
          life: 0.22 + Math.random() * 0.12,
          maxLife: 0.34,
        });
      }
    }

    spawnSweat(x, y, dir, count) {
      for (let i = 0; i < count; i++) {
        const spread = (Math.random() - 0.5) * 1.4;
        const angle = (dir >= 0 ? -0.35 : Math.PI + 0.35) + spread;
        const speed = 130 + Math.random() * 270;
        this.particles.push({
          x,
          y,
          vx: Math.cos(angle) * speed,
          vy: Math.sin(angle) * speed - 70,
          size: 3 + Math.random() * 3.8,
          color: Math.random() < 0.2 ? "#0f0f13" : "#ffffff",
          life: 0.35 + Math.random() * 0.28,
          maxLife: 0.63,
        });
      }
    }

    spawnImpactStar(x, y, radius, color) {
      this.impactStars.push({
        x,
        y,
        radius,
        color,
        rot: Math.random() * Math.PI,
        life: 0.16,
        maxLife: 0.16,
      });
    }

    spawnPopup(x, y, jpText, subText, color, scale = 1) {
      this.popups.push({
        x,
        y,
        vy: -48,
        jpText,
        subText,
        color,
        scale,
        life: 0.78,
        maxLife: 0.78,
      });
    }

    updateEffects(dt) {
      if (this.shake > 0) this.shake = Math.max(0, this.shake - dt * 42);
      if (this.impactInvertTimer > 0) this.impactInvertTimer = Math.max(0, this.impactInvertTimer - dt);
      if (this.speedLinesTimer > 0) this.speedLinesTimer = Math.max(0, this.speedLinesTimer - dt);
      if (this.banner.timer > 0) this.banner.timer = Math.max(0, this.banner.timer - dt);
      if (this.cutIn.timer > 0) this.cutIn.timer = Math.max(0, this.cutIn.timer - dt);

      for (let i = this.particles.length - 1; i >= 0; i--) {
        const p = this.particles[i];
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        p.vy += 700 * dt;
        p.life -= dt;
        if (p.life <= 0) this.particles.splice(i, 1);
      }

      for (let i = this.impactStars.length - 1; i >= 0; i--) {
        this.impactStars[i].life -= dt;
        if (this.impactStars[i].life <= 0) this.impactStars.splice(i, 1);
      }

      for (let i = this.popups.length - 1; i >= 0; i--) {
        const pop = this.popups[i];
        pop.y += pop.vy * dt;
        pop.life -= dt;
        if (pop.life <= 0) this.popups.splice(i, 1);
      }
    }

    update(realDt) {
      // Smooth slow-motion timer runs in real time so slow-mo lasts the exact intended duration!
      if (this.slowMoTimer > 0) {
        this.slowMoTimer = Math.max(0, this.slowMoTimer - realDt);
        if (this.slowMoTimer === 0) {
          this.timeScale = 1.0;
        }
      }
      const dt = realDt * this.timeScale;
      this.time += dt;
      this.updateCamera(realDt);

      if (this.mode !== "fighting") {
        if (this.player) this.player.animTime += dt;
        if (this.opponent) this.opponent.animTime += dt;
        this.updateEffects(dt);
        return;
      }

      if (this.paused) return;

      this.updateEffects(dt);

      if (this.hitstop > 0) {
        this.hitstop = Math.max(0, this.hitstop - realDt);
        if (DebugLog) DebugLog.recordFrame(this, null, null);
        return;
      }

      if (this.downState.active) {
        this.player.update(dt, this.opponent, null, this);
        this.opponent.update(dt, this.player, null, this);
        if (DebugLog) DebugLog.recordFrame(this, null, null);

        const downed = this.downState.fighter;

        if (downed.knockdowns >= 3) {
          this.downState.countTimer -= dt;
          if (this.downState.countTimer <= 0) {
            this.triggerBanner("T.K.O.!!", "#d92626", 1.6);
            this.endBout(downed !== this.player, "T.K.O. (3 KNOCKDOWNS)");
          }
          return;
        }

        if (downed === this.player) {
          downed.downRecoverProgress = Math.max(0, downed.downRecoverProgress - dt * 12);
        }

        this.downState.countTimer -= dt;
        if (this.downState.countTimer <= 0) {
          this.downState.count++;
          this.downState.countTimer = 0.85;
          Audio.playBlock();

          if (downed !== this.player && this.downState.count >= this.downState.aiRiseAt) {
            this.riseFromDown(downed);
            return;
          }

          if (this.downState.count >= 10) {
            this.triggerBanner("K.O.!!", "#d92626", 1.6);
            this.endBout(downed !== this.player, "KNOCKOUT (10-COUNT)");
          }
        }
        return;
      }

      const playerInput = this.getPlayerInput();
      const aiInput = this.ai.getInput(dt, this.opponent, this.player);

      this.player.update(dt, this.opponent, playerInput, this);
      this.opponent.update(dt, this.player, aiInput, this);
      if (DebugLog) DebugLog.recordFrame(this, playerInput, aiInput);
      this.decayInputBuffer(dt);

      this.roundTimer -= dt;
      if (this.roundTimer <= 0) {
        if (this.round < this.maxRounds) {
          this.round++;
          this.roundTimer = 90;
          this.clearInputBuffer();
          this.player.resetForRound(340, 1);
          this.opponent.resetForRound(760, -1);
          Audio.playBell(2);
          this.triggerBanner(`ROUND ${this.round} — FIGHT!`, "#f59e0b", 1.3);
        } else {
          const pScore = this.player.hp / this.player.maxHp - this.player.knockdowns * 0.2;
          const oScore = this.opponent.hp / this.opponent.maxHp - this.opponent.knockdowns * 0.2;
          this.endBout(pScore >= oScore, "JUDGES' DECISION");
        }
      }
    }

    loop(ts) {
      const dt = Math.min(0.05, (ts - this.lastFrame) / 1000);
      this.lastFrame = ts;

      this.handleGamepadFrame();
      this.update(dt);
      Renderer.drawScene(this.ctx, this);

      requestAnimationFrame((nextTs) => this.loop(nextTs));
    }
  }

  window.addEventListener("DOMContentLoaded", () => {
    window.IppoGame.instance = new BoxingGame();
  });

  return BoxingGame;
})();
