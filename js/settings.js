window.IppoGame = window.IppoGame || {};

window.IppoGame.Settings = (function () {
  const STORAGE_KEY = "ippo_boxing_settings_v1";

  const ACTIONS = [
    { id: "left", label: "Move Left" },
    { id: "right", label: "Move Right" },
    { id: "guard", label: "Peek-a-Boo Guard" },
    { id: "weave", label: "Weave Dash" },
    { id: "jab", label: "Left Jab" },
    { id: "liver", label: "Liver Blow / Hook" },
    { id: "gazelle", label: "Gazelle Punch" },
    { id: "dempsey", label: "Dempsey Roll (100% Spirit)" },
    { id: "pause", label: "Pause / Resume" },
  ];

  // Standard XInput / W3C Gamepad button names
  const PAD_BUTTON_NAMES = {
    0: "A / Cross",
    1: "B / Circle",
    2: "X / Square",
    3: "Y / Triangle",
    4: "LB / L1",
    5: "RB / R1",
    6: "LT / L2",
    7: "RT / R2",
    8: "Back / Share",
    9: "Start / Options",
    10: "L3",
    11: "R3",
    12: "D-Pad Up",
    13: "D-Pad Down",
    14: "D-Pad Left",
    15: "D-Pad Right",
  };

  const DEFAULTS = {
    displayMode: "windowed", // "windowed" | "fullscreen"
    keys: {
      left: "KeyA",
      right: "KeyD",
      guard: "KeyS",
      weave: "Space",
      jab: "KeyJ",
      liver: "KeyK",
      gazelle: "KeyL",
      dempsey: "KeyU",
      pause: "KeyP",
    },
    pad: {
      left: 14, // D-Pad Left (Left Stick X also works automatically!)
      right: 15, // D-Pad Right
      guard: 4, // LB / L1 (also D-Pad Down)
      weave: 0, // A / Cross
      jab: 2, // X / Square
      liver: 3, // Y / Triangle
      gazelle: 1, // B / Circle
      dempsey: 5, // RB / R1 (also RT)
      pause: 9, // Start
    },
  };

  let state = load();
  let prevPadButtons = [];
  let prevStickDir = { x: 0, y: 0 };
  let connectedPadName = null;

  function cloneDefaults() {
    return {
      displayMode: DEFAULTS.displayMode,
      keys: { ...DEFAULTS.keys },
      pad: { ...DEFAULTS.pad },
    };
  }

  function load() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return cloneDefaults();
      const parsed = JSON.parse(raw);
      return {
        displayMode: parsed.displayMode === "fullscreen" ? "fullscreen" : "windowed",
        keys: { ...DEFAULTS.keys, ...(parsed.keys || {}) },
        pad: { ...DEFAULTS.pad, ...(parsed.pad || {}) },
      };
    } catch {
      return cloneDefaults();
    }
  }

  function save() {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
    } catch {
      // Ignore storage quota errors
    }
  }

  function resetDefaults() {
    state = cloneDefaults();
    save();
    applyDisplayMode(state.displayMode);
    return state;
  }

  function get() {
    return state;
  }

  function setKeyBind(actionId, code) {
    if (!state.keys.hasOwnProperty(actionId)) return;
    state.keys[actionId] = code;
    save();
  }

  function setPadBind(actionId, buttonIndex) {
    if (!state.pad.hasOwnProperty(actionId)) return;
    state.pad[actionId] = buttonIndex;
    save();
  }

  function formatKeyCode(code) {
    if (!code) return "—";
    if (code.startsWith("Key")) return code.slice(3);
    if (code.startsWith("Digit")) return code.slice(5);
    if (code === "Space") return "SPACE";
    if (code === "ArrowLeft") return "←";
    if (code === "ArrowRight") return "→";
    if (code === "ArrowUp") return "↑";
    if (code === "ArrowDown") return "↓";
    return code.toUpperCase();
  }

  function formatPadButton(idx) {
    if (idx === null || idx === undefined) return "—";
    return PAD_BUTTON_NAMES[idx] || `Btn ${idx}`;
  }

  // Native Desktop Bridge (supports Wry/Tauri window.ipc AND WebView2 postMessage; falls back cleanly to browser Fullscreen API)
  function isDesktopApp() {
    return Boolean(
      (window.ipc && typeof window.ipc.postMessage === "function") ||
        (window.chrome && window.chrome.webview && window.chrome.webview.postMessage)
    );
  }

  function sendNative(cmd, payload = {}) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(JSON.stringify({ cmd, ...payload }));
      return true;
    }
    if (window.chrome && window.chrome.webview && window.chrome.webview.postMessage) {
      window.chrome.webview.postMessage({ cmd, ...payload });
      return true;
    }
    return false;
  }

  function applyDisplayMode(mode) {
    state.displayMode = mode === "fullscreen" ? "fullscreen" : "windowed";
    save();
    if (sendNative("setDisplayMode", { mode: state.displayMode })) {
      return;
    }
    // Browser fallback
    if (state.displayMode === "fullscreen") {
      if (!document.fullscreenElement && document.documentElement.requestFullscreen) {
        document.documentElement.requestFullscreen().catch(() => {});
      }
    } else if (document.fullscreenElement && document.exitFullscreen) {
      document.exitFullscreen().catch(() => {});
    }
  }

  function minimizeWindow() {
    sendNative("minimize");
  }

  function exitApp() {
    if (!sendNative("exit")) {
      window.close();
    }
  }

  // Gamepad API polling: returns { moveX, guard, justPressed: { weave, jab, liver, gazelle, dempsey, pause }, anyButtonJustPressed, padName }
  function pollGamepad() {
    const pads = navigator.getGamepads ? navigator.getGamepads() : [];
    let pad = null;
    for (let i = 0; i < pads.length; i++) {
      if (pads[i] && pads[i].connected) {
        pad = pads[i];
        break;
      }
    }

    if (!pad) {
      connectedPadName = null;
      prevPadButtons = [];
      prevStickDir = { x: 0, y: 0 };
      return null;
    }

    connectedPadName = pad.id;
    const pressed = pad.buttons.map((b) => Boolean(b && (b.pressed || b.value > 0.5)));
    const justPressedIdx = [];
    for (let i = 0; i < pressed.length; i++) {
      if (pressed[i] && !prevPadButtons[i]) {
        justPressedIdx.push(i);
      }
    }

    const isDown = (idx) => idx !== undefined && idx !== null && Boolean(pressed[idx]);
    const wasJustPressed = (idx) => idx !== undefined && idx !== null && Boolean(pressed[idx] && !prevPadButtons[idx]);

    // Left stick + D-Pad movement
    let moveX = 0;
    const axisX = pad.axes && pad.axes.length > 0 ? pad.axes[0] : 0;
    const axisY = pad.axes && pad.axes.length > 1 ? pad.axes[1] : 0;
    if (axisX < -0.35 || isDown(state.pad.left)) moveX -= 1;
    if (axisX > 0.35 || isDown(state.pad.right)) moveX += 1;

    const guard = isDown(state.pad.guard) || isDown(13) || axisY > 0.55;

    // Edge-triggered menu navigation (D-Pad OR Left Stick)
    const stickX = axisX < -0.55 ? -1 : axisX > 0.55 ? 1 : 0;
    const stickY = axisY < -0.55 ? -1 : axisY > 0.55 ? 1 : 0;
    let navX = 0;
    let navY = 0;
    if (wasJustPressed(14) || (stickX === -1 && prevStickDir.x !== -1)) navX = -1;
    if (wasJustPressed(15) || (stickX === 1 && prevStickDir.x !== 1)) navX = 1;
    if (wasJustPressed(12) || (stickY === -1 && prevStickDir.y !== -1)) navY = -1;
    if (wasJustPressed(13) || (stickY === 1 && prevStickDir.y !== 1)) navY = 1;
    prevStickDir = { x: stickX, y: stickY };

    const result = {
      padName: pad.id,
      moveX,
      guard,
      navX,
      navY,
      menuConfirm: wasJustPressed(0) || wasJustPressed(9), // A/Cross or Start
      menuBack: wasJustPressed(1), // B/Circle
      justPressedIdx,
      justPressed: {
        weave: wasJustPressed(state.pad.weave),
        jab: wasJustPressed(state.pad.jab),
        liver: wasJustPressed(state.pad.liver),
        gazelle: wasJustPressed(state.pad.gazelle),
        dempsey: wasJustPressed(state.pad.dempsey) || wasJustPressed(7),
        pause: wasJustPressed(state.pad.pause),
      },
    };

    prevPadButtons = pressed;
    return result;
  }

  function getConnectedPadName() {
    return connectedPadName;
  }

  return {
    ACTIONS,
    get,
    setKeyBind,
    setPadBind,
    resetDefaults,
    formatKeyCode,
    formatPadButton,
    isDesktopApp,
    applyDisplayMode,
    minimizeWindow,
    exitApp,
    pollGamepad,
    getConnectedPadName,
  };
})();
