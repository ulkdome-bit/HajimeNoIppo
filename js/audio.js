window.IppoGame = window.IppoGame || {};

window.IppoGame.Audio = (function () {
  let ctx = null;
  let muted = false;

  function ensureCtx() {
    if (muted) return null;
    if (!ctx) {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return null;
      ctx = new AudioCtx();
    }
    if (ctx.state === "suspended") {
      ctx.resume().catch(() => {});
    }
    return ctx;
  }

  function createNoiseBuffer(audioCtx, duration) {
    const sampleRate = audioCtx.sampleRate;
    const length = Math.floor(sampleRate * duration);
    const buffer = audioCtx.createBuffer(1, length, sampleRate);
    const data = buffer.getChannelData(0);
    for (let i = 0; i < length; i++) {
      data[i] = Math.random() * 2 - 1;
    }
    return buffer;
  }

  function playWhoosh(pitch = 1) {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;
    const src = c.createBufferSource();
    src.buffer = createNoiseBuffer(c, 0.14);

    const filter = c.createBiquadFilter();
    filter.type = "bandpass";
    filter.frequency.setValueAtTime(900 * pitch, now);
    filter.frequency.exponentialRampToValueAtTime(240 * pitch, now + 0.13);
    filter.Q.value = 1.6;

    const gain = c.createGain();
    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(0.18, now + 0.03);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.14);

    src.connect(filter);
    filter.connect(gain);
    gain.connect(c.destination);
    src.start(now);
  }

  function playHit(type = "light", combo = 1) {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;
    // Subtle pitch/punch escalation as combo climbs!
    const comboMult = 1 + Math.min(6, Math.max(0, combo - 1)) * 0.055;

    // Low thump oscillator
    const osc = c.createOscillator();
    const oscGain = c.createGain();
    osc.type = type === "heavy" || type === "counter" ? "triangle" : "sine";

    const startFreq = (type === "heavy" ? 170 : type === "counter" ? 260 : 140) * comboMult;
    const endFreq = type === "heavy" ? 36 : 48;
    const dur = type === "heavy" || type === "counter" ? 0.24 : 0.12;

    osc.frequency.setValueAtTime(startFreq, now);
    osc.frequency.exponentialRampToValueAtTime(endFreq, now + dur);

    oscGain.gain.setValueAtTime(type === "heavy" || type === "counter" ? 0.5 : 0.28, now);
    oscGain.gain.exponentialRampToValueAtTime(0.001, now + dur);

    osc.connect(oscGain);
    oscGain.connect(c.destination);
    osc.start(now);
    osc.stop(now + dur);

    // Leather snap noise
    const noise = c.createBufferSource();
    noise.buffer = createNoiseBuffer(c, dur);
    const filter = c.createBiquadFilter();
    filter.type = "lowpass";
    filter.frequency.setValueAtTime(type === "counter" ? 3200 : type === "heavy" ? 1800 : 1400, now);
    filter.frequency.exponentialRampToValueAtTime(250, now + dur);

    const nGain = c.createGain();
    nGain.gain.setValueAtTime(type === "heavy" || type === "counter" ? 0.42 : 0.22, now);
    nGain.gain.exponentialRampToValueAtTime(0.001, now + dur);

    noise.connect(filter);
    filter.connect(nGain);
    nGain.connect(c.destination);
    noise.start(now);

    if (type === "counter") {
      // Dramatic sharp sting
      const sting = c.createOscillator();
      const sGain = c.createGain();
      sting.type = "sawtooth";
      sting.frequency.setValueAtTime(880, now);
      sting.frequency.exponentialRampToValueAtTime(440, now + 0.18);
      sGain.gain.setValueAtTime(0.16, now);
      sGain.gain.exponentialRampToValueAtTime(0.001, now + 0.18);
      sting.connect(sGain);
      sGain.connect(c.destination);
      sting.start(now);
      sting.stop(now + 0.18);
    }
  }

  function playBlock() {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;
    const osc = c.createOscillator();
    const gain = c.createGain();
    osc.type = "sine";
    osc.frequency.setValueAtTime(115, now);
    osc.frequency.exponentialRampToValueAtTime(55, now + 0.09);
    gain.gain.setValueAtTime(0.24, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.09);
    osc.connect(gain);
    gain.connect(c.destination);
    osc.start(now);
    osc.stop(now + 0.09);
  }

  function playBell(count = 1) {
    const c = ensureCtx();
    if (!c) return;
    for (let i = 0; i < count; i++) {
      const start = c.currentTime + i * 0.22;
      const freqs = [820, 1640, 2480, 3190];
      freqs.forEach((f, idx) => {
        const osc = c.createOscillator();
        const gain = c.createGain();
        osc.type = "sine";
        osc.frequency.setValueAtTime(f, start);
        const amp = 0.22 / (idx + 1);
        gain.gain.setValueAtTime(amp, start);
        gain.gain.exponentialRampToValueAtTime(0.0008, start + 0.85);
        osc.connect(gain);
        gain.connect(c.destination);
        osc.start(start);
        osc.stop(start + 0.86);
      });
    }
  }

  function playJetEngine() {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;
    const dur = 1.65;

    // Iconic Ippo Dempsey Roll jet turbine whine + roar
    const osc = c.createOscillator();
    const oscGain = c.createGain();
    osc.type = "sawtooth";
    osc.frequency.setValueAtTime(190, now);
    osc.frequency.exponentialRampToValueAtTime(920, now + 0.55);
    osc.frequency.linearRampToValueAtTime(740, now + dur);

    oscGain.gain.setValueAtTime(0.001, now);
    oscGain.gain.linearRampToValueAtTime(0.14, now + 0.25);
    oscGain.gain.exponentialRampToValueAtTime(0.001, now + dur);

    const filter = c.createBiquadFilter();
    filter.type = "bandpass";
    filter.frequency.setValueAtTime(600, now);
    filter.frequency.exponentialRampToValueAtTime(2200, now + 0.6);
    filter.Q.value = 2.4;

    osc.connect(filter);
    filter.connect(oscGain);
    oscGain.connect(c.destination);
    osc.start(now);
    osc.stop(now + dur);

    // Turbine air roar
    const noise = c.createBufferSource();
    noise.buffer = createNoiseBuffer(c, dur);
    const nFilter = c.createBiquadFilter();
    nFilter.type = "bandpass";
    nFilter.frequency.setValueAtTime(450, now);
    nFilter.frequency.exponentialRampToValueAtTime(1600, now + 0.6);
    nFilter.Q.value = 1.2;

    const nGain = c.createGain();
    nGain.gain.setValueAtTime(0.01, now);
    nGain.gain.linearRampToValueAtTime(0.24, now + 0.3);
    nGain.gain.exponentialRampToValueAtTime(0.001, now + dur);

    noise.connect(nFilter);
    nFilter.connect(nGain);
    nGain.connect(c.destination);
    noise.start(now);
  }

  function playDown() {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;
    const osc = c.createOscillator();
    const gain = c.createGain();
    osc.type = "sawtooth";
    osc.frequency.setValueAtTime(150, now);
    osc.frequency.exponentialRampToValueAtTime(32, now + 0.5);
    gain.gain.setValueAtTime(0.35, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.52);
    osc.connect(gain);
    gain.connect(c.destination);
    osc.start(now);
    osc.stop(now + 0.52);
  }

  function playWeave() {
    playWhoosh(1.45);
  }

  function playStep(isBack = false) {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;
    const src = c.createBufferSource();
    src.buffer = createNoiseBuffer(c, 0.055);
    const filter = c.createBiquadFilter();
    filter.type = "bandpass";
    filter.frequency.setValueAtTime(isBack ? 720 : 540, now);
    filter.Q.value = 1.8;

    const gain = c.createGain();
    gain.gain.setValueAtTime(0.055, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.055);

    src.connect(filter);
    filter.connect(gain);
    gain.connect(c.destination);
    src.start(now);
  }

  function playGuardCrush() {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;

    // Glass/shield shatter burst + heavy sub-drop
    const noise = c.createBufferSource();
    noise.buffer = createNoiseBuffer(c, 0.34);
    const hp = c.createBiquadFilter();
    hp.type = "bandpass";
    hp.frequency.setValueAtTime(2400, now);
    hp.frequency.exponentialRampToValueAtTime(520, now + 0.32);
    hp.Q.value = 1.4;
    const nGain = c.createGain();
    nGain.gain.setValueAtTime(0.45, now);
    nGain.gain.exponentialRampToValueAtTime(0.001, now + 0.34);
    noise.connect(hp);
    hp.connect(nGain);
    nGain.connect(c.destination);
    noise.start(now);

    const osc = c.createOscillator();
    const oGain = c.createGain();
    osc.type = "sawtooth";
    osc.frequency.setValueAtTime(340, now);
    osc.frequency.exponentialRampToValueAtTime(52, now + 0.3);
    oGain.gain.setValueAtTime(0.28, now);
    oGain.gain.exponentialRampToValueAtTime(0.001, now + 0.32);
    osc.connect(oGain);
    oGain.connect(c.destination);
    osc.start(now);
    osc.stop(now + 0.33);
  }

  function playCrowdRoar(intensity = 1) {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;
    const dur = 0.85 * intensity;
    const src = c.createBufferSource();
    src.buffer = createNoiseBuffer(c, dur);

    const bp = c.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.setValueAtTime(650, now);
    bp.frequency.linearRampToValueAtTime(1150, now + dur * 0.35);
    bp.frequency.exponentialRampToValueAtTime(480, now + dur);
    bp.Q.value = 0.9;

    const gain = c.createGain();
    gain.gain.setValueAtTime(0.001, now);
    gain.gain.linearRampToValueAtTime(Math.min(0.22, 0.14 * intensity), now + 0.12);
    gain.gain.exponentialRampToValueAtTime(0.001, now + dur);

    src.connect(bp);
    bp.connect(gain);
    gain.connect(c.destination);
    src.start(now);
  }

  function playCancel() {
    const c = ensureCtx();
    if (!c) return;
    const now = c.currentTime;
    const osc = c.createOscillator();
    const gain = c.createGain();
    osc.type = "triangle";
    osc.frequency.setValueAtTime(660, now);
    osc.frequency.exponentialRampToValueAtTime(1120, now + 0.055);
    gain.gain.setValueAtTime(0.11, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.06);
    osc.connect(gain);
    gain.connect(c.destination);
    osc.start(now);
    osc.stop(now + 0.065);
  }

  function toggleMute() {
    muted = !muted;
    return muted;
  }

  function isMuted() {
    return muted;
  }

  return {
    playWhoosh,
    playHit,
    playBlock,
    playBell,
    playJetEngine,
    playDown,
    playWeave,
    playStep,
    playGuardCrush,
    playCrowdRoar,
    playCancel,
    toggleMute,
    isMuted,
  };
})();
