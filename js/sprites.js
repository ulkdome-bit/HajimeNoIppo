window.IppoGame = window.IppoGame || {};

window.IppoGame.Sprites = (function () {
  const BASE_POSES = ["idle", "guard", "jab", "heavy", "hitstun", "down"];
  const bank = {};

  function isChromaGreen(r, g, b) {
    return g > 110 && g - r > 32 && g - b > 32 && g > r * 1.22 && g > b * 1.22;
  }

  function processCell(srcCanvas, sx, sy, sw, sh, isAlreadyTransparent) {
    const c = document.createElement("canvas");
    c.width = sw;
    c.height = sh;
    const ctx = c.getContext("2d");
    ctx.drawImage(srcCanvas, sx, sy, sw, sh, 0, 0, sw, sh);

    const imgData = ctx.getImageData(0, 0, sw, sh);
    const data = imgData.data;

    let minX = sw,
      minY = sh,
      maxX = 0,
      maxY = 0;

    for (let y = 0; y < sh; y++) {
      for (let x = 0; x < sw; x++) {
        const idx = (y * sw + x) * 4;
        const r = data[idx];
        const g = data[idx + 1];
        const b = data[idx + 2];

        if (!isAlreadyTransparent && isChromaGreen(r, g, b)) {
          data[idx + 3] = 0;
        } else {
          if (!isAlreadyTransparent) {
            const maxRB = Math.max(r, b);
            if (g > maxRB + 12 && g > 75) {
              const excess = g - maxRB;
              if (excess > 48 && g > 130) {
                data[idx + 3] = Math.max(0, Math.round(255 - (excess - 48) * 5));
              }
              data[idx + 1] = maxRB;
            }
          }

          if (data[idx + 3] > 28) {
            if (x < minX) minX = x;
            if (x > maxX) maxX = x;
            if (y < minY) minY = y;
            if (y > maxY) maxY = y;
          }
        }
      }
    }

    ctx.putImageData(imgData, 0, 0);
    if (maxX <= minX || maxY <= minY) return null;

    const pad = 2;
    const tx = Math.max(0, minX - pad);
    const ty = Math.max(0, minY - pad);
    const tw = Math.min(sw - tx, maxX - minX + 1 + pad * 2);
    const th = Math.min(sh - ty, maxY - minY + 1 + pad * 2);

    const trimmed = document.createElement("canvas");
    trimmed.width = tw;
    trimmed.height = th;
    trimmed.getContext("2d").drawImage(c, tx, ty, tw, th, 0, 0, tw, th);

    const flash = document.createElement("canvas");
    flash.width = tw;
    flash.height = th;
    const fCtx = flash.getContext("2d");
    fCtx.drawImage(trimmed, 0, 0);
    fCtx.globalCompositeOperation = "source-in";
    fCtx.fillStyle = "#ffffff";
    fCtx.fillRect(0, 0, tw, th);

    const ghost = document.createElement("canvas");
    ghost.width = tw;
    ghost.height = th;
    const gCtx = ghost.getContext("2d");
    gCtx.drawImage(trimmed, 0, 0);
    gCtx.globalCompositeOperation = "source-in";
    gCtx.fillStyle = "#0f0f13";
    gCtx.fillRect(0, 0, tw, th);

    return { canvas: trimmed, flash, ghost, w: tw, h: th };
  }

  function sliceGrid(img, cols, rows, isPng) {
    const src = document.createElement("canvas");
    src.width = img.naturalWidth;
    src.height = img.naturalHeight;
    src.getContext("2d").drawImage(img, 0, 0);

    const cw = Math.floor(src.width / cols);
    const ch = Math.floor(src.height / rows);
    const insetX = Math.floor(cw * 0.015);
    const insetY = Math.floor(ch * 0.015);
    const frames = [];

    for (let r = 0; r < rows; r++) {
      for (let c = 0; c < cols; c++) {
        const sprite = processCell(
          src,
          c * cw + insetX,
          r * ch + insetY,
          cw - insetX * 2,
          ch - insetY * 2,
          isPng
        );
        if (sprite) frames.push(sprite);
      }
    }
    return frames;
  }

  function loadOptionalStrip(id, animKey, url, cols, rows) {
    const img = new Image();
    img.onload = () => {
      const isPng = url.toLowerCase().endsWith(".png");
      const frames = sliceGrid(img, cols, rows, isPng);
      if (frames.length > 0 && bank[id]) {
        bank[id].anims[animKey] = frames;
      }
    };
    img.onerror = () => {
      // Optional multi-frame sheet not present yet; graceful fallback to base poses
    };
    img.src = url;
  }

  function loadFighterSheet(id, url) {
    bank[id] = { ready: false, poses: {}, anims: {} };
    const img = new Image();
    img.onload = () => {
      const isPng = url.toLowerCase().endsWith(".png");
      const frames = sliceGrid(img, 3, 2, isPng);
      frames.forEach((frame, idx) => {
        if (BASE_POSES[idx]) {
          bank[id].poses[BASE_POSES[idx]] = frame;
        }
      });
      bank[id].ready = Boolean(bank[id].poses.idle);
    };
    img.src = url;

    // Auto-discover optional multi-frame realistic boxing sheets when added:
    // - <id>_walk_fwd.jpg  (2x2 = 4-frame style-specific forward walk cycle)
    // - <id>_walk_back.jpg (2x2 = 4-frame style-specific backing-up walk cycle)
    // - <id>_specials.jpg  (2x2 = 4-frame weave + signature moves)
    loadOptionalStrip(id, "walkFwd", `assets/sprites/${id}_walk_fwd.jpg`, 2, 2);
    loadOptionalStrip(id, "walkBack", `assets/sprites/${id}_walk_back.jpg`, 2, 2);
    loadOptionalStrip(id, "specials", `assets/sprites/${id}_specials.jpg`, 2, 2);
  }

  function preloadAll() {
    const { PLAYER_CONFIG, OPPONENTS } = window.IppoGame.Data;
    [PLAYER_CONFIG, ...OPPONENTS].forEach((cfg) => {
      loadFighterSheet(cfg.id, `assets/sprites/${cfg.id}.jpg`);
    });
  }

  function getPose(id, poseName) {
    const entry = bank[id];
    if (!entry || !entry.ready) return null;
    return entry.poses[poseName] || entry.poses.idle || null;
  }

  function getAnimFrame(id, animKey, frameIndex) {
    const entry = bank[id];
    if (!entry || !entry.anims[animKey] || entry.anims[animKey].length === 0) return null;
    const frames = entry.anims[animKey];
    const idx = ((frameIndex % frames.length) + frames.length) % frames.length;
    return frames[idx];
  }

  function hasAnim(id, animKey) {
    const entry = bank[id];
    return Boolean(entry && entry.anims[animKey] && entry.anims[animKey].length > 0);
  }

  return {
    preloadAll,
    getPose,
    getAnimFrame,
    hasAnim,
  };
})();
