window.IppoGame = window.IppoGame || {};

window.IppoGame.DebugLog = (function () {
  const { FPS } = window.IppoGame.Data;

  let activeMatch = null;
  let completedMatches = [];
  let pendingEvents = [];

  function startMatch(meta) {
    pendingEvents = [];
    activeMatch = {
      id: `match_${Date.now()}`,
      startedAt: new Date().toISOString(),
      endedAt: null,
      difficulty: meta.difficulty,
      tournamentMode: meta.tournamentMode,
      player: meta.playerName,
      opponent: meta.opponentName,
      opponentId: meta.opponentId,
      result: null,
      totalFrames: 0,
      eventFrames: [], // indices of frames that contain at least one combat event
      frames: [],
    };
  }

  function logEvent(type, details = {}) {
    if (!activeMatch) return;
    pendingEvents.push({ type, ...details });
  }

  function snapshotFighter(f, input, ai) {
    const snap = {
      x: Math.round(f.x),
      vx: Math.round(f.vx),
      hp: f.hp,
      st: Math.round(f.stamina),
      sp: Math.round(f.spirit),
      kd: f.knockdowns,
      st8: f.state,
      mv: f.currentMove || null,
      ph: f.movePhase !== "none" ? f.movePhase : null,
      mF: f.state === "attack" ? Math.max(0, Math.round(f.moveTimer * FPS)) : 0,
      sF:
        f.state === "hitstun" || f.state === "blockstun" || f.state === "weave"
          ? Math.max(0, Math.round(f.stateTimer * FPS))
          : 0,
      inv: f.invulnTimer > 0,
    };

    if (input) {
      snap.in = {
        mx: input.moveX || 0,
        g: Boolean(input.guard),
        w: Boolean(input.weave),
        a: input.attack || null,
        d: Boolean(input.dempsey),
      };
    }

    if (ai) {
      snap.ai = {
        q: ai.queuedFollowUp || null,
        rep: ai.playerRepeatCount || 0,
        gd: Number((ai.playerGuardDuration || 0).toFixed(2)),
      };
    }

    return snap;
  }

  function recordFrame(game, playerInput, aiInput) {
    if (!activeMatch || !game.player || !game.opponent) return;

    const frameIdx = activeMatch.frames.length;
    const ev = pendingEvents.length > 0 ? pendingEvents.slice() : null;
    pendingEvents = [];

    if (ev) {
      activeMatch.eventFrames.push(frameIdx);
    }

    activeMatch.frames.push({
      f: frameIdx,
      t: Number(game.time.toFixed(3)),
      r: game.round,
      rt: Number(Math.max(0, game.roundTimer).toFixed(2)),
      hs: Math.round(game.hitstop * FPS),
      dn: game.downState.active ? game.downState.count : null,
      dist: Math.round(Math.abs(game.opponent.x - game.player.x)),
      buf: {
        a: game.buffered.attack || null,
        aF: Math.round(game.buffered.attackTimer * FPS),
        w: Boolean(game.buffered.weave),
        d: Boolean(game.buffered.dempsey),
      },
      p: snapshotFighter(game.player, playerInput, null),
      o: snapshotFighter(game.opponent, aiInput, game.ai),
      ev,
    });
    activeMatch.totalFrames = activeMatch.frames.length;
  }

  function endMatch(summary) {
    if (!activeMatch) return null;
    activeMatch.endedAt = new Date().toISOString();
    activeMatch.result = summary;
    completedMatches.unshift(activeMatch);
    if (completedMatches.length > 5) {
      completedMatches.pop();
    }
    const finished = activeMatch;
    activeMatch = null;
    return finished;
  }

  function getLatestMatch() {
    return completedMatches[0] || activeMatch || null;
  }

  function getCompletedMatches() {
    return completedMatches;
  }

  function exportJSON(match) {
    const target = match || getLatestMatch();
    if (!target) return;
    const blob = new Blob([JSON.stringify(target, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `ippo-match-${target.opponentId || "bout"}-${target.id}.json`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  }

  return {
    startMatch,
    logEvent,
    recordFrame,
    endMatch,
    getLatestMatch,
    getCompletedMatches,
    exportJSON,
  };
})();
