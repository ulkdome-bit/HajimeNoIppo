window.IppoGame = window.IppoGame || {};

window.IppoGame.Renderer = (function () {
  const { RING, MOVES, PLAYER_CONFIG, OPPONENTS } = window.IppoGame.Data;
  const Sprites = window.IppoGame.Sprites;

  if (Sprites) {
    Sprites.preloadAll();
  }

  const PAPER = "#f5f0e4";
  const PAPER_DIM = "#e8e0ce";
  const INK = "#0f0f13";

  // Preload generated inked manga portraits
  const portraits = {};
  function preloadPortraits() {
    [PLAYER_CONFIG, ...OPPONENTS].forEach((cfg) => {
      if (!cfg.portrait) return;
      const img = new Image();
      img.src = cfg.portrait;
      portraits[cfg.id] = img;
    });
  }
  preloadPortraits();

  // Procedural Manga Screentone & Hatching Patterns (cached)
  let patterns = null;
  function getPatterns(ctx) {
    if (patterns) return patterns;

    function makeDotPattern(size, radius, alpha) {
      const c = document.createElement("canvas");
      c.width = size;
      c.height = size;
      const g = c.getContext("2d");
      g.fillStyle = `rgba(15, 15, 19, ${alpha})`;
      g.beginPath();
      g.arc(size * 0.25, size * 0.25, radius, 0, Math.PI * 2);
      g.arc(size * 0.75, size * 0.75, radius, 0, Math.PI * 2);
      g.fill();
      return ctx.createPattern(c, "repeat");
    }

    function makeHatchPattern(size, lineWidth, alpha, cross = false) {
      const c = document.createElement("canvas");
      c.width = size;
      c.height = size;
      const g = c.getContext("2d");
      g.strokeStyle = `rgba(15, 15, 19, ${alpha})`;
      g.lineWidth = lineWidth;
      g.beginPath();
      g.moveTo(-2, size + 2);
      g.lineTo(size + 2, -2);
      if (cross) {
        g.moveTo(-2, -2);
        g.lineTo(size + 2, size + 2);
      }
      g.stroke();
      return ctx.createPattern(c, "repeat");
    }

    patterns = {
      toneLight: makeDotPattern(8, 1.15, 0.22),
      toneMed: makeDotPattern(7, 1.55, 0.42),
      toneDark: makeDotPattern(6, 1.9, 0.68),
      hatch: makeHatchPattern(7, 1.1, 0.36, false),
      crossHatch: makeHatchPattern(8, 1.1, 0.44, true),
    };
    return patterns;
  }

  function drawScene(ctx, game) {
    const W = RING.width;
    const H = RING.height;
    const pat = getPatterns(ctx);

    ctx.save();

    // Dynamic Ring Camera Zoom & Pan (tracks infighting pocket & zooms on Knockdowns/Counters!)
    if (game.camera && game.camera.zoom > 1.001) {
      const z = game.camera.zoom;
      const focusY = 395;
      ctx.translate(W / 2, focusY);
      ctx.scale(z, z);
      ctx.translate(-game.camera.x, -focusY);
    }

    if (game.shake > 0.2) {
      const sx = (Math.random() - 0.5) * game.shake * 2;
      const sy = (Math.random() - 0.5) * game.shake * 2;
      ctx.translate(sx, sy);
    }

    drawMangaArena(ctx, W, H, game, pat);

    // Draw fighters (downed fighter on mat first, otherwise attacking fighter in front)
    if (game.player && game.opponent) {
      if (
        game.opponent.state === "down" ||
        (game.player.state === "attack" && game.opponent.state !== "attack" && game.player.state !== "down")
      ) {
        drawFighter(ctx, game.opponent, pat, game);
        drawFighter(ctx, game.player, pat, game);
      } else {
        drawFighter(ctx, game.player, pat, game);
        drawFighter(ctx, game.opponent, pat, game);
      }
    }

    drawEffects(ctx, game);

    // Manga radial focus/speed lines (集中線)
    if (game.speedLinesTimer > 0) {
      drawShuchusen(ctx, W, H, game.speedLinesColor, Math.min(1, game.speedLinesTimer * 2.2));
    }

    // Iconic Hajime no Ippo negative-invert impact frame!
    if (game.impactInvertTimer > 0) {
      ctx.save();
      ctx.globalCompositeOperation = "difference";
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(0, 0, W, H);
      ctx.restore();
    }

    ctx.restore();

    // Diagonal Manga Panel Cut-In (Koma) during Dempsey Roll / Rival Signature Moves!
    if (game.cutIn && game.cutIn.timer > 0) {
      drawMangaCutIn(ctx, W, H, game.cutIn);
    }

    // Crisp Manga HUD
    if (game.player && game.opponent) {
      drawHUD(ctx, W, H, game, pat);
      drawComboCounters(ctx, W, game);
      if (game.showFrameData) {
        drawFrameDataMeter(ctx, W, H, game);
      }
    }

    // Knockdown count overlay
    if (game.downState.active) {
      drawDownOverlay(ctx, W, H, game);
    }

    // Center dramatic banner
    if (game.banner.timer > 0) {
      drawBanner(ctx, W, H, game.banner);
    }

    // Subtle inner manga page frame border
    ctx.save();
    ctx.strokeStyle = INK;
    ctx.lineWidth = 6;
    ctx.strokeRect(3, 3, W - 6, H - 6);
    ctx.restore();
  }

  function drawMangaArena(ctx, W, H, game, pat) {
    // Deep sumi-ink arena upper (beta) + warm manga paper lower
    ctx.fillStyle = "#121217";
    ctx.fillRect(0, 0, W, 360);

    // Screentone spotlight cones from ceiling
    ctx.save();
    const beams = [210, 550, 890];
    beams.forEach((bx) => {
      ctx.fillStyle = "rgba(245, 240, 228, 0.13)";
      ctx.beginPath();
      ctx.moveTo(bx - 32, 0);
      ctx.lineTo(bx + 32, 0);
      ctx.lineTo(bx + 210, 455);
      ctx.lineTo(bx - 210, 455);
      ctx.closePath();
      ctx.fill();
    });
    ctx.restore();

    // Korakuen Hall manga banner
    ctx.save();
    ctx.fillStyle = PAPER;
    ctx.strokeStyle = INK;
    ctx.lineWidth = 3.5;
    ctx.fillRect(350, 114, 400, 38);
    ctx.strokeRect(350, 114, 400, 38);
    ctx.fillStyle = INK;
    ctx.font = '900 17px "Meiryo", Impact, sans-serif';
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText("後楽園ホール  •  KORAKUEN HALL", W / 2, 134);
    ctx.restore();

    // Inked crowd stands with subtle screentone & excited silhouettes
    ctx.save();
    ctx.fillStyle = "#1e1e26";
    ctx.fillRect(0, 290, W, 80);
    const bob = Math.sin(game.time * 4.5) * 2;
    for (let x = 14; x < W; x += 24) {
      const h = 20 + ((x * 29) % 22);
      const y = 342 - h + (x % 48 === 0 ? bob : -bob);
      ctx.fillStyle = INK;
      ctx.beginPath();
      ctx.arc(x, y, 8.5, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillRect(x - 11, y + 6, 22, 42);
      // Manga rim-light stroke on crowd heads
      ctx.strokeStyle = "rgba(245, 240, 228, 0.25)";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.arc(x, y, 8.5, -Math.PI * 0.85, -Math.PI * 0.15);
      ctx.stroke();
    }
    ctx.restore();

    // Mid-arena manga paper backdrop behind ropes
    ctx.fillStyle = PAPER;
    ctx.fillRect(0, 355, W, 112);
    ctx.fillStyle = pat.toneLight;
    ctx.fillRect(0, 355, W, 112);

    // Horizontal manga speed/atmosphere ink lines behind ring
    ctx.save();
    ctx.strokeStyle = "rgba(15, 15, 19, 0.14)";
    ctx.lineWidth = 1.5;
    for (let y = 362; y < 462; y += 9) {
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(W, y);
      ctx.stroke();
    }
    ctx.restore();

    // Fill behind ring mat side triangles so no previous-frame trail ever shows
    ctx.fillStyle = INK;
    ctx.fillRect(0, 464, W, 78);

    // Ring Canvas Mat (perspective trapezoid)
    ctx.save();
    ctx.fillStyle = PAPER;
    ctx.beginPath();
    ctx.moveTo(54, 464);
    ctx.lineTo(W - 54, 464);
    ctx.lineTo(W, 540);
    ctx.lineTo(0, 540);
    ctx.closePath();
    ctx.fill();

    // Subtle halftone texture on mat edges
    ctx.fillStyle = pat.toneLight;
    ctx.fill();

    // Center ring ink ellipse & perspective crease lines
    ctx.strokeStyle = "rgba(15, 15, 19, 0.22)";
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    ctx.ellipse(W / 2, 502, 130, 17, 0, 0, Math.PI * 2);
    ctx.stroke();

    // Ring mat top border line
    ctx.strokeStyle = INK;
    ctx.lineWidth = 4;
    ctx.beginPath();
    ctx.moveTo(54, 464);
    ctx.lineTo(W - 54, 464);
    ctx.stroke();

    // Ring Apron (heavy black beta + cross-hatch)
    ctx.fillStyle = INK;
    ctx.fillRect(0, 538, W, H - 538);
    ctx.fillStyle = PAPER_DIM;
    ctx.fillRect(0, 538, W, 6);
    ctx.strokeStyle = INK;
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.moveTo(0, 538);
    ctx.lineTo(W, 538);
    ctx.stroke();

    // Corner Posts (Red/Dark Ink Left, Tone/Ink Right)
    drawCornerPost(ctx, 68, 270, 468, "#b91c1c", pat);
    drawCornerPost(ctx, W - 68, 270, 468, "#1e293b", pat);

    // 3 Ring Ropes with crisp G-pen ink lines
    const ropeYs = [310, 364, 418];
    ropeYs.forEach((ry) => {
      ctx.strokeStyle = INK;
      ctx.lineWidth = 7.5;
      ctx.beginPath();
      ctx.moveTo(74, ry);
      ctx.lineTo(W - 74, ry);
      ctx.stroke();

      ctx.strokeStyle = PAPER;
      ctx.lineWidth = 2.8;
      ctx.beginPath();
      ctx.moveTo(74, ry - 0.8);
      ctx.lineTo(W - 74, ry - 0.8);
      ctx.stroke();
    });
    ctx.restore();
  }

  function drawCornerPost(ctx, x, topY, botY, accent, pat) {
    ctx.fillStyle = PAPER;
    ctx.fillRect(x - 13, topY, 26, botY - topY);
    ctx.fillStyle = pat.toneMed;
    ctx.fillRect(x - 13, topY, 26, botY - topY);
    // Corner accent stripe
    ctx.fillStyle = accent;
    ctx.fillRect(x - 13, topY + 14, 10, botY - topY - 24);
    ctx.strokeStyle = INK;
    ctx.lineWidth = 4;
    ctx.strokeRect(x - 13, topY, 26, botY - topY);

    // Top cap
    ctx.fillStyle = INK;
    ctx.fillRect(x - 16, topY - 8, 32, 10);
  }

  // =========================================================================
  // ANIME SPRITE FIGHTER RENDERER (with procedural fallback while loading)
  // =========================================================================
  function getSpritePoseName(f) {
    if (f.state === "down") return "down";
    if (f.state === "hitstun") return "hitstun";
    if (f.state === "guard" || f.state === "blockstun") return "guard";
    if (f.state === "weave") return "guard";
    if (f.state === "attack" && f.currentMove) {
      if (f.movePhase === "startup") return "idle";
      if (f.currentMove === "dempsey") {
        return Math.sin(f.animTime * 28) >= 0 ? "heavy" : "jab";
      }
      if (f.currentMove === "jab" || f.currentMove === "flickerJab") return "jab";
      return "heavy";
    }
    return "idle";
  }

  // Clean, unbroken anime boxing footwork cycle:
  // Uses dedicated 4-frame walkFwd / walkBack sprite sheets automatically when present,
  // with clean whole-sprite boxing bounce-shuffle fallback until those sheets are added.
  function drawAnimeWalkCycle(ctx, f, x, y, pat) {
    const phase = f.walkCycle || f.animTime * 11;
    const isBackingUp = f.walkDir < 0;
    const animKey = isBackingUp ? "walkBack" : "walkFwd";

    if (Sprites && Sprites.hasAnim(f.config.id, animKey)) {
      const frameIdx = Math.floor((phase / (Math.PI * 2)) * 4);
      const sprite = Sprites.getAnimFrame(f.config.id, animKey, frameIdx);
      const refFrame = Sprites.getAnimFrame(f.config.id, animKey, 0);
      if (sprite && refFrame) {
        const hScale = f.config.heightScale || 1;
        const scale = (212 * hScale) / refFrame.h;
        const drawW = sprite.w * scale;
        const drawH = sprite.h * scale;

        ctx.save();
        ctx.fillStyle = pat.toneDark;
        ctx.beginPath();
        ctx.ellipse(x, y + 6, 54, 12, 0, 0, Math.PI * 2);
        ctx.fill();

        ctx.translate(x, y + 8);
        ctx.scale(f.facing, 1);
        ctx.drawImage(sprite.canvas, -drawW / 2, -drawH, drawW, drawH);
        ctx.restore();
        return true;
      }
    }

    const stepWave = Math.sin(phase);
    const hop = Math.abs(stepWave);
    const poseName = isBackingUp
      ? stepWave > 0.15 ? "guard" : "idle"
      : stepWave < -0.55 ? "guard" : "idle";

    const sprite = Sprites ? Sprites.getPose(f.config.id, poseName) : null;
    const baseIdle = Sprites ? Sprites.getPose(f.config.id, "idle") : null;
    if (!sprite || !baseIdle) return false;

    const hScale = f.config.heightScale || 1;
    // Uniform scale anchored to idle height so every pose keeps identical head/body/boot size!
    const scale = (212 * hScale) / baseIdle.h;
    const drawW = sprite.w * scale;
    const drawH = sprite.h * scale;

    // Grounded boxing-rhythm bounce, weight-shift shear, and squash/stretch (100% intact art!)
    const hopY = isBackingUp ? -hop * 6 : -hop * 8;
    const scaleX = 1 + (hop - 0.5) * 0.06;
    const scaleY = 1 - (hop - 0.5) * 0.045;
    const shearX = isBackingUp
      ? 0.055 + stepWave * 0.025
      : -0.055 + stepWave * 0.025;

    ctx.save();

    // Halftone ground shadow shrinks slightly at peak of boxing hop
    ctx.fillStyle = pat.toneDark;
    ctx.beginPath();
    ctx.ellipse(x, y + 6, 54 - hop * 5, 12 - hop * 1.5, 0, 0, Math.PI * 2);
    ctx.fill();

    ctx.translate(x, y + 8 + hopY);
    ctx.scale(f.facing * scaleX, scaleY);
    ctx.transform(1, 0, shearX, 1, 0, 0);

    ctx.drawImage(sprite.canvas, -drawW / 2, -drawH, drawW, drawH);

    ctx.restore();
    return true;
  }

  function drawAnimeSprite(ctx, f, x, y, pat, isGhost) {
    if (f.state === "walk" && !isGhost && f.flashTimer <= 0) {
      if (drawAnimeWalkCycle(ctx, f, x, y, pat)) {
        return true;
      }
    }

    const poseName = getSpritePoseName(f);
    const sprite = Sprites ? Sprites.getPose(f.config.id, poseName) : null;
    const baseIdle = Sprites ? Sprites.getPose(f.config.id, "idle") : null;
    if (!sprite || !baseIdle) return false;

    const hScale = f.config.heightScale || 1;
    const isDown = poseName === "down";
    // Use ONE uniform scale anchored to the fighter's idle pose height so guard,
    // punches, hitstun, and knockdown poses all keep 100% consistent proportions!
    const scale = (212 * hScale) / baseIdle.h;
    const drawW = sprite.w * scale;
    const drawH = sprite.h * scale;

    // Subtle 2D anime squash-and-stretch + dynamic fighting-game motion
    let scaleX = 1;
    let scaleY = 1;
    let offsetX = 0;
    let offsetY = 0;
    let tilt = 0;

    if (!isDown) {
      const breathe = Math.sin(f.animTime * 7.5) * 0.015;
      scaleY += breathe;
      scaleX -= breathe * 0.5;

      if (f.state === "walk") {
        offsetY = Math.abs(Math.sin(f.animTime * 13)) * -6;
        tilt = (f.vx * f.facing > 0 ? 0.035 : -0.025);
      } else if (f.state === "weave") {
        scaleY = 0.84;
        scaleX = 1.09;
        tilt = 0.14;
        offsetX = 14;
      } else if (f.state === "attack" && f.movePhase === "startup") {
        scaleY = 0.94;
        scaleX = 1.04;
        offsetX = -10;
        tilt = -0.05;
      } else if (f.state === "attack" && f.movePhase === "active") {
        if (f.currentMove === "dempsey") {
          const sway = Math.sin(f.animTime * 26);
          offsetX = sway * 26;
          scaleY = 0.90 + Math.abs(Math.cos(f.animTime * 26)) * 0.08;
          tilt = sway * 0.12;
        } else {
          offsetX = 18;
          scaleX = 1.06;
          scaleY = 0.97;
          tilt = 0.04;
        }
      } else if (f.state === "hitstun") {
        offsetX = -12;
        tilt = -0.06;
      } else if (f.state === "blockstun") {
        offsetX = -6;
        scaleY = 0.96;
      }
    }

    ctx.save();

    // Halftone ground shadow
    if (!isGhost) {
      ctx.fillStyle = pat.toneDark;
      ctx.beginPath();
      ctx.ellipse(x, y + 6, isDown ? 86 : 54, 12, 0, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.translate(x + offsetX * f.facing, y + 8 + offsetY);
    // Sendo's knocked-down sprite is drawn mirrored horizontally relative to the others
    const spriteFlip = isDown && f.config.id === "sendo" ? -1 : 1;
    ctx.scale(f.facing * spriteFlip * scaleX, scaleY);
    if (tilt !== 0) ctx.rotate(tilt);

    // Offset slightly forward for punching poses so extended fist reaches out toward opponent
    const anchorShiftX = poseName === "jab" || poseName === "heavy" ? drawW * 0.14 : 0;
    const imgToDraw = isGhost ? sprite.ghost : f.flashTimer > 0 ? sprite.flash : sprite.canvas;

    ctx.drawImage(imgToDraw, -drawW / 2 + anchorShiftX, -drawH, drawW, drawH);

    // Signature Telegraph Glint during rival/special startup
    if (f.state === "attack" && f.movePhase === "startup" && !isGhost && f.currentMove) {
      const move = MOVES[f.currentMove];
      if (move && (move.telegraphColor || f.currentMove === "gazelle" || f.currentMove === "dempsey")) {
        const col = move.telegraphColor || "#d92626";
        ctx.save();
        ctx.fillStyle = "#ffffff";
        ctx.strokeStyle = col;
        ctx.lineWidth = 2.5;
        drawGlintStar(ctx, 22, -drawH * 0.68, 22);
        ctx.restore();
      }
    }

    // Active punch ink-brush speed arc!
    if (f.state === "attack" && f.movePhase === "active" && !isGhost && f.currentMove) {
      const reach = f.currentMove === "flickerJab" ? 132 : 98;
      const py = f.currentMove === "liver" ? -drawH * 0.52 : f.currentMove === "gazelle" || f.currentMove === "smash" ? -drawH * 0.85 : -drawH * 0.72;
      drawPunchBrushSmear(ctx, 18, -drawH * 0.64, reach, py, f.currentMove, f.config.accentColor);
    }

    // Cancel-confirm spark when nailing Jab -> Liver -> Gazelle -> Dempsey!
    if (f.cancelFlashTimer > 0 && !isGhost) {
      ctx.save();
      ctx.fillStyle = "#facc15";
      ctx.strokeStyle = "#ffffff";
      ctx.lineWidth = 2.5;
      drawGlintStar(ctx, 28, -drawH * 0.66, 26);
      ctx.restore();
    }

    // Guard flash shock arc
    if ((f.state === "guard" || f.state === "blockstun") && f.guardFlashTimer > 0 && !isGhost) {
      ctx.save();
      ctx.strokeStyle = "#f59e0b";
      ctx.lineWidth = 4.5;
      ctx.beginPath();
      ctx.arc(38, -drawH * 0.66, 42, -Math.PI * 0.4, Math.PI * 0.4);
      ctx.stroke();
      ctx.restore();
    }

    ctx.restore();
    return true;
  }

  function drawFighter(ctx, f, pat, game) {
    // Hit-vibration during hitstop! Defender vibrates horizontally while attacker's glove stays buried!
    const vibX =
      game && game.hitstop > 0 && f.hitVibrate > 0.5
        ? Math.sin(performance.now() * 0.09) * f.hitVibrate
        : 0;
    const renderX = f.x + vibX;

    // Dempsey Roll rapid figure-8 anime afterimages
    if (f.state === "attack" && f.currentMove === "dempsey" && f.movePhase === "active") {
      for (let i = 3; i >= 1; i--) {
        ctx.save();
        ctx.globalAlpha = 0.28 / i;
        const offset = Math.sin(f.animTime * 28 - i * 0.9) * 32;
        if (!drawAnimeSprite(ctx, f, renderX - f.facing * (i * 12) + offset, f.y, pat, true)) {
          drawAnatomicalBoxer(ctx, f, renderX - f.facing * (i * 12) + offset, f.y, pat, true);
        }
        ctx.restore();
      }
    } else if (f.state === "weave") {
      for (let i = 2; i >= 1; i--) {
        ctx.save();
        ctx.globalAlpha = 0.28 / i;
        if (!drawAnimeSprite(ctx, f, renderX - f.weaveDir * (i * 18), f.y, pat, true)) {
          drawAnatomicalBoxer(ctx, f, renderX - f.weaveDir * (i * 18), f.y, pat, true);
        }
        ctx.restore();
      }
    }

    if (!drawAnimeSprite(ctx, f, renderX, f.y, pat, false)) {
      drawAnatomicalBoxer(ctx, f, renderX, f.y, pat, false);
    }

    // Iconic Hajime no Ippo glowing eye-trail!
    if (f.eyeTrail.length > 1 && f.state !== "down") {
      ctx.save();
      const glowColor = f.config.eyeGlowColor || "#22c55e";
      for (let i = 0; i < f.eyeTrail.length - 1; i++) {
        const a = f.eyeTrail[i];
        const b = f.eyeTrail[i + 1];
        const ratio = 1 - i / f.eyeTrail.length;
        ctx.strokeStyle = glowColor;
        ctx.globalAlpha = ratio * 0.78;
        ctx.lineWidth = 5 * ratio;
        ctx.lineCap = "round";
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();

        ctx.strokeStyle = "#ffffff";
        ctx.globalAlpha = ratio * 0.9;
        ctx.lineWidth = 2 * ratio;
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
      }
      ctx.restore();
    }
  }

  function drawAnatomicalBoxer(ctx, f, x, y, pat, isGhost) {
    const cfg = f.config;
    const h = cfg.heightScale || 1;
    const b = cfg.buildScale || 1;
    const dir = f.facing;

    ctx.save();

    // Halftone ground shadow
    if (!isGhost) {
      ctx.fillStyle = pat.toneDark;
      ctx.beginPath();
      ctx.ellipse(x, y + 6, f.state === "down" ? 76 : 48, 11, 0, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.translate(x, y);
    ctx.scale(dir, 1);

    if (f.state === "down") {
      ctx.translate(0, -14);
      ctx.rotate(-Math.PI / 2 + 0.08);
    }

    // Dynamic boxing posture offsets
    let bobY = Math.sin(f.animTime * 8) * 3.5;
    let leanX = 8; // Boxers naturally lean slightly forward into stance
    let crouch = 4;

    if (f.state === "walk") {
      bobY = Math.abs(Math.sin(f.animTime * 13)) * -6;
      leanX = 12;
    } else if (f.state === "guard") {
      crouch = 14;
      leanX = 2;
    } else if (f.state === "weave") {
      crouch = 38;
      leanX = 28;
    } else if (f.state === "hitstun") {
      leanX = -22;
      bobY = -4;
      crouch = 2;
    } else if (f.state === "attack" && f.currentMove === "dempsey" && f.movePhase === "active") {
      crouch = 20 + Math.abs(Math.cos(f.animTime * 26)) * 18;
      leanX = 12 + Math.sin(f.animTime * 26) * 28;
    } else if (f.state === "attack" && f.movePhase === "startup") {
      leanX = -10;
      crouch = 14;
    } else if (f.state === "attack" && f.movePhase === "active") {
      leanX = 24;
      crouch = 8;
    }

    const skinFill = f.flashTimer > 0 ? "#ffffff" : isGhost ? INK : PAPER;
    const hipY = -78 * h + crouch + bobY;
    const waistY = -96 * h + crouch + bobY;
    const shoulderY = -142 * h + crouch + bobY;
    const headY = -172 * h + crouch + bobY;

    const stride = f.state === "walk" ? Math.sin(f.animTime * 13) * 16 : 0;

    // 1. BACK LEG (thigh -> bent knee -> calf -> laced boot)
    drawBentLeg(
      ctx,
      -12,
      hipY + 8,
      -26 + stride * 0.5,
      hipY * 0.48,
      -34 + stride * 0.7,
      0,
      skinFill,
      pat,
      isGhost,
      true
    );

    // 2. FRONT LEG
    drawBentLeg(
      ctx,
      14,
      hipY + 8,
      28 - stride * 0.5,
      hipY * 0.45,
      26 - stride * 0.7,
      0,
      skinFill,
      pat,
      isGhost,
      false
    );

    // Compute 2-segment arm joints (shoulder -> elbow -> glove)
    const arms = computeArmJoints(f, shoulderY, leanX);

    // 3. BACKGROUND (FAR-SIDE) ARM — drawn BEHIND torso & foreground arm!
    drawBentArm(
      ctx,
      16 + leanX * 0.55,
      shoulderY + 6,
      arms.backElbowX,
      arms.backElbowY,
      arms.backGloveX,
      arms.backGloveY,
      skinFill,
      cfg,
      pat,
      isGhost,
      true
    );

    // 4. BOXING TRUNKS (sculpted folds + manga screentone/ink style)
    drawTrunks(ctx, hipY, waistY, b, cfg, pat, isGhost);

    // 5. ANATOMICAL TORSO (V-taper lats, pecs, abs, heavy ink hatching)
    drawTorso(ctx, waistY, shoulderY, leanX, b, skinFill, pat, isGhost);

    // 6. SIDE-PROFILE MANGA HEAD + ICONIC HAIR
    const headX = 6 + leanX * 0.78;
    drawMangaHead(ctx, headX, headY, cfg.hairStyle, f, skinFill, pat, isGhost);

    // 7. TAPERED INK-BRUSH PUNCH SMEAR (during active punch!)
    const isActiveAttack = f.state === "attack" && f.movePhase === "active";
    if (isActiveAttack && !isGhost) {
      drawPunchBrushSmear(
        ctx,
        -12 + leanX * 0.55,
        shoulderY + 10,
        arms.frontGloveX,
        arms.frontGloveY,
        f.currentMove,
        cfg.accentColor
      );
    }

    // 8. FOREGROUND (NEAR-SIDE) ARM & SCULPTED LEATHER GLOVE — always in front!
    drawBentArm(
      ctx,
      -12 + leanX * 0.55,
      shoulderY + 10,
      arms.frontElbowX,
      arms.frontElbowY,
      arms.frontGloveX,
      arms.frontGloveY,
      skinFill,
      cfg,
      pat,
      isGhost,
      false
    );

    // Telegraph glint on signature windup
    if (f.state === "attack" && f.movePhase === "startup" && !isGhost && f.currentMove) {
      const move = MOVES[f.currentMove];
      if (move && (move.telegraphColor || f.currentMove === "gazelle" || f.currentMove === "dempsey")) {
        const col = move.telegraphColor || "#d92626";
        ctx.save();
        ctx.strokeStyle = col;
        ctx.lineWidth = 3.5;
        const r = 22 + Math.sin(f.animTime * 42) * 4;
        ctx.beginPath();
        ctx.arc(arms.frontGloveX, arms.frontGloveY, r, 0, Math.PI * 2);
        ctx.stroke();
        // 4-point manga gleam star
        ctx.fillStyle = "#ffffff";
        ctx.strokeStyle = col;
        ctx.lineWidth = 2;
        drawGlintStar(ctx, arms.frontGloveX, arms.frontGloveY, 16);
        ctx.restore();
      }
    }

    // Peek-a-Boo Guard shock arcs
    if (f.state === "guard" && !isGhost) {
      ctx.save();
      ctx.strokeStyle = f.guardFlashTimer > 0 ? "#d92626" : INK;
      ctx.lineWidth = f.guardFlashTimer > 0 ? 4.5 : 2.5;
      ctx.beginPath();
      ctx.arc(36, shoulderY - 4, 34, -Math.PI * 0.38, Math.PI * 0.38);
      ctx.stroke();
      ctx.restore();
    }

    ctx.restore();
  }

  function drawBentLeg(ctx, hx, hy, kx, ky, fx, fy, skin, pat, isGhost, isBack) {
    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // Outer ink silhouette
    ctx.strokeStyle = INK;
    ctx.lineWidth = 21;
    ctx.beginPath();
    ctx.moveTo(hx, hy);
    ctx.lineTo(kx, ky);
    ctx.lineTo(fx, fy - 14);
    ctx.stroke();

    // Inner leg fill
    ctx.strokeStyle = skin;
    ctx.lineWidth = 14;
    ctx.beginPath();
    ctx.moveTo(hx, hy);
    ctx.lineTo(kx, ky);
    ctx.lineTo(fx, fy - 14);
    ctx.stroke();

    // Screentone shadow on back leg / calf
    if (!isGhost) {
      ctx.strokeStyle = isBack ? pat.toneMed : pat.toneLight;
      ctx.lineWidth = 13;
      ctx.beginPath();
      ctx.moveTo(hx - 2, hy);
      ctx.lineTo(kx - 2, ky);
      ctx.lineTo(fx - 2, fy - 14);
      ctx.stroke();
    }

    // High-top laced boxing boot
    ctx.fillStyle = INK;
    ctx.strokeStyle = INK;
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    ctx.moveTo(fx - 9, fy - 24);
    ctx.lineTo(fx + 7, fy - 24);
    ctx.lineTo(fx + 10, fy - 10);
    ctx.lineTo(fx + 22, fy - 5);
    ctx.lineTo(fx + 22, fy);
    ctx.lineTo(fx - 10, fy);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();

    // White boot sole & top trim
    if (!isGhost) {
      ctx.fillStyle = PAPER;
      ctx.fillRect(fx - 9, fy - 4, 30, 3);
      ctx.fillRect(fx - 8, fy - 23, 14, 4);
    }
    ctx.restore();
  }

  function drawTrunks(ctx, hipY, waistY, b, cfg, pat, isGhost) {
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(-22 * b, waistY);
    ctx.lineTo(22 * b, waistY);
    ctx.lineTo(27 * b, hipY + 26);
    ctx.lineTo(5, hipY + 26);
    ctx.lineTo(0, hipY + 14);
    ctx.lineTo(-5, hipY + 26);
    ctx.lineTo(-27 * b, hipY + 26);
    ctx.closePath();

    if (isGhost) {
      ctx.fillStyle = INK;
      ctx.fill();
    } else if (cfg.trunksStyle === "ink") {
      ctx.fillStyle = INK;
      ctx.fill();
    } else if (cfg.trunksStyle === "dark") {
      ctx.fillStyle = "#1c1c24";
      ctx.fill();
      ctx.fillStyle = pat.hatch;
      ctx.fill();
    } else if (cfg.trunksStyle === "stripe") {
      ctx.fillStyle = PAPER;
      ctx.fill();
      ctx.fillStyle = pat.toneMed;
      ctx.fill();
      // Tiger stripe trim on Sendo's trunks
      ctx.fillStyle = INK;
      ctx.fillRect(10 * b, waistY + 8, 9 * b, hipY + 18 - waistY);
    } else {
      ctx.fillStyle = PAPER;
      ctx.fill();
      ctx.fillStyle = pat.toneMed;
      ctx.fill();
    }

    ctx.strokeStyle = INK;
    ctx.lineWidth = 3.5;
    ctx.stroke();

    // Waistband
    if (!isGhost) {
      ctx.fillStyle = cfg.trunksTrim || PAPER;
      ctx.fillRect(-21 * b, waistY, 42 * b, 9);
      ctx.strokeStyle = INK;
      ctx.lineWidth = 2.8;
      ctx.strokeRect(-21 * b, waistY, 42 * b, 9);

      // Fabric fold ink lines
      ctx.strokeStyle = cfg.trunksStyle === "ink" || cfg.trunksStyle === "dark" ? "rgba(245,240,228,0.35)" : INK;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.moveTo(-10 * b, waistY + 13);
      ctx.lineTo(-14 * b, hipY + 22);
      ctx.moveTo(10 * b, waistY + 13);
      ctx.lineTo(14 * b, hipY + 22);
      ctx.stroke();
    }
    ctx.restore();
  }

  function drawTorso(ctx, waistY, shoulderY, leanX, b, skin, pat, isGhost) {
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(-19 * b, waistY + 2);
    ctx.lineTo(19 * b, waistY + 2);
    // Athletic lats flare up to shoulders
    ctx.quadraticCurveTo(25 * b + leanX * 0.3, (waistY + shoulderY) * 0.5, 28 * b + leanX * 0.55, shoulderY + 4);
    ctx.lineTo(16 * b + leanX * 0.55, shoulderY - 4);
    ctx.lineTo(-16 * b + leanX * 0.55, shoulderY - 4);
    ctx.lineTo(-26 * b + leanX * 0.55, shoulderY + 4);
    ctx.quadraticCurveTo(-24 * b + leanX * 0.2, (waistY + shoulderY) * 0.5, -19 * b, waistY + 2);
    ctx.closePath();

    ctx.fillStyle = skin;
    ctx.fill();

    // Manga muscle shading (back-side screentone + hatching)
    if (!isGhost) {
      ctx.save();
      ctx.clip();
      ctx.fillStyle = pat.toneLight;
      ctx.fillRect(-36 * b, shoulderY - 8, 34 * b + leanX * 0.35, waistY - shoulderY + 16);
      ctx.fillStyle = pat.hatch;
      ctx.fillRect(-36 * b, shoulderY + 12, 24 * b + leanX * 0.25, waistY - shoulderY);
      ctx.restore();
    }

    ctx.strokeStyle = INK;
    ctx.lineWidth = 3.5;
    ctx.stroke();

    // Detailed manga anatomical ink linework (collarbone, pecs, serratus, abs)
    if (!isGhost) {
      ctx.strokeStyle = INK;
      ctx.lineWidth = 2;
      ctx.beginPath();
      // Pec line
      ctx.moveTo(-8 + leanX * 0.45, shoulderY + 22);
      ctx.quadraticCurveTo(4 + leanX * 0.45, shoulderY + 28, 18 + leanX * 0.45, shoulderY + 20);
      // Center sternum & abs
      ctx.moveTo(4 + leanX * 0.35, shoulderY + 24);
      ctx.lineTo(2 + leanX * 0.15, waistY - 6);
      // Rib / serratus ticks
      ctx.moveTo(-12 + leanX * 0.25, shoulderY + 34);
      ctx.lineTo(-5 + leanX * 0.25, shoulderY + 36);
      ctx.moveTo(-11 + leanX * 0.2, shoulderY + 42);
      ctx.lineTo(-4 + leanX * 0.2, shoulderY + 44);
      ctx.stroke();
    }

    ctx.restore();
  }

  function drawBentArm(ctx, sx, sy, ex, ey, gx, gy, skin, cfg, pat, isGhost, isBack) {
    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // Deltoid shoulder cap
    ctx.fillStyle = skin;
    ctx.strokeStyle = INK;
    ctx.lineWidth = 3;
    ctx.beginPath();
    ctx.arc(sx, sy, 11, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();

    // Upper arm + forearm (bent elbow!)
    ctx.strokeStyle = INK;
    ctx.lineWidth = 17;
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.lineTo(ex, ey);
    ctx.lineTo(gx, gy);
    ctx.stroke();

    ctx.strokeStyle = skin;
    ctx.lineWidth = 11;
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.lineTo(ex, ey);
    ctx.lineTo(gx, gy);
    ctx.stroke();

    if (!isGhost && isBack) {
      ctx.strokeStyle = pat.toneMed;
      ctx.lineWidth = 10;
      ctx.beginPath();
      ctx.moveTo(sx, sy);
      ctx.lineTo(ex, ey);
      ctx.lineTo(gx, gy);
      ctx.stroke();
    }

    // Sculpted Leather Boxing Glove with wrist tape & manga shading
    const angle = Math.atan2(gy - ey, gx - ex);
    ctx.translate(gx, gy);
    ctx.rotate(angle);

    // Wrist tape cuff
    if (!isGhost) {
      ctx.fillStyle = PAPER;
      ctx.strokeStyle = INK;
      ctx.lineWidth = 2.5;
      ctx.fillRect(-19, -8, 10, 16);
      ctx.strokeRect(-19, -8, 10, 16);
    }

    // Glove main body
    ctx.beginPath();
    ctx.ellipse(2, 0, 18, 14, 0, 0, Math.PI * 2);
    if (isGhost) {
      ctx.fillStyle = INK;
    } else if (cfg.gloveShade === "ink") {
      ctx.fillStyle = "#16161c";
    } else if (cfg.gloveShade === "dark") {
      ctx.fillStyle = "#22222b";
    } else {
      ctx.fillStyle = PAPER;
    }
    ctx.fill();

    if (!isGhost) {
      ctx.save();
      ctx.clip();
      if (cfg.gloveShade === "tone") {
        ctx.fillStyle = pat.toneMed;
        ctx.fillRect(-20, -20, 44, 40);
      }
      // Heavy ink underside shadow on glove
      ctx.fillStyle = INK;
      ctx.beginPath();
      ctx.ellipse(2, 11, 20, 10, 0, 0, Math.PI * 2);
      ctx.fill();
      // Crisp white manga leather highlight crescent
      ctx.fillStyle = "rgba(255, 255, 255, 0.72)";
      ctx.beginPath();
      ctx.ellipse(3, -6, 9, 3.2, -0.15, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    }

    ctx.strokeStyle = INK;
    ctx.lineWidth = 3.5;
    ctx.stroke();

    // Glove thumb curve
    ctx.beginPath();
    ctx.arc(-1, 9, 6.5, 0, Math.PI);
    ctx.stroke();

    ctx.restore();
  }

  function drawMangaHead(ctx, hx, hy, hairStyle, f, skin, pat, isGhost) {
    ctx.save();
    ctx.translate(hx, hy);

    // Neck
    ctx.fillStyle = skin;
    ctx.strokeStyle = INK;
    ctx.lineWidth = 3;
    ctx.fillRect(-8, 12, 16, 16);
    ctx.strokeRect(-8, 12, 16, 16);

    // Sculpted side-profile manga skull + jawline + nose bridge
    ctx.beginPath();
    ctx.moveTo(-16, -14);
    ctx.quadraticCurveTo(0, -24, 16, -14); // forehead
    ctx.lineTo(18, -4); // brow ridge
    ctx.lineTo(22, 2); // sharp manga nose tip
    ctx.lineTo(17, 5); // under nose
    ctx.lineTo(17, 13); // lips / chin
    ctx.lineTo(11, 19); // chin point
    ctx.lineTo(-4, 18); // jaw angle
    ctx.lineTo(-16, 8); // back of jaw
    ctx.closePath();
    ctx.fillStyle = skin;
    ctx.fill();

    // Heavy manga brow/cheek shadow
    if (!isGhost) {
      ctx.save();
      ctx.clip();
      ctx.fillStyle = pat.toneLight;
      ctx.fillRect(-18, -14, 24, 34);
      // Dark shadow band under forehead/eyebrow (classic Morikawa intensity!)
      ctx.fillStyle = "rgba(15, 15, 19, 0.25)";
      ctx.fillRect(2, -10, 18, 8);
      ctx.restore();
    }

    ctx.strokeStyle = INK;
    ctx.lineWidth = 3.2;
    ctx.stroke();

    if (!isGhost) {
      // Intense Manga Eyebrow (thick angled ink slash)
      ctx.strokeStyle = INK;
      ctx.lineWidth = 3.8;
      ctx.beginPath();
      ctx.moveTo(4, -8);
      ctx.lineTo(17, -4);
      ctx.stroke();

      // Piercing Manga Eye (with glowing iris when eyeGlowTimer > 0!)
      const glowing = f.eyeGlowTimer > 0;
      ctx.fillStyle = glowing ? (f.config.eyeGlowColor || "#22c55e") : INK;
      ctx.fillRect(9, -3, 6, 4);
      if (glowing) {
        ctx.fillStyle = "#ffffff";
        ctx.fillRect(11, -2, 3, 2);
      }

      // Gritted teeth / intense mouth
      ctx.strokeStyle = INK;
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      if (f.state === "attack" || f.state === "hitstun") {
        ctx.fillStyle = "#ffffff";
        ctx.fillRect(9, 9, 8, 4.5);
        ctx.strokeRect(9, 9, 8, 4.5);
      } else {
        ctx.moveTo(9, 11);
        ctx.lineTo(16, 10.5);
        ctx.stroke();
      }

      // Iconic Manga Hair Silhouettes (heavy sumi ink + white highlight streaks)
      drawMangaHair(ctx, hairStyle);
    }

    ctx.restore();
  }

  function drawMangaHair(ctx, hairStyle) {
    ctx.fillStyle = INK;
    ctx.strokeStyle = INK;
    ctx.lineWidth = 2;

    if (hairStyle === "ippo") {
      // Ippo's iconic short spiky featherweight hair
      ctx.beginPath();
      ctx.moveTo(-18, 4);
      ctx.lineTo(-24, -10);
      ctx.lineTo(-19, -22);
      ctx.lineTo(-8, -31);
      ctx.lineTo(-1, -24);
      ctx.lineTo(8, -32);
      ctx.lineTo(17, -23);
      ctx.lineTo(22, -11);
      ctx.lineTo(14, -13);
      ctx.lineTo(6, -15);
      ctx.lineTo(-6, -11);
      ctx.lineTo(-12, 2);
      ctx.closePath();
      ctx.fill();
    } else if (hairStyle === "miyata") {
      // Miyata's sleek swept-back hair with razor-sharp bangs
      ctx.beginPath();
      ctx.moveTo(-20, 6);
      ctx.lineTo(-29, -8);
      ctx.lineTo(-20, -24);
      ctx.lineTo(-4, -29);
      ctx.lineTo(14, -26);
      ctx.lineTo(25, -9);
      ctx.lineTo(16, -7);
      ctx.lineTo(12, -14);
      ctx.lineTo(2, -12);
      ctx.lineTo(-11, -8);
      ctx.lineTo(-14, 4);
      ctx.closePath();
      ctx.fill();
    } else if (hairStyle === "mashiba") {
      // Mashiba's long jagged Grim Reaper bangs casting shadow over brow
      ctx.beginPath();
      ctx.moveTo(-20, 14);
      ctx.lineTo(-26, -12);
      ctx.lineTo(-14, -29);
      ctx.lineTo(6, -30);
      ctx.lineTo(21, -20);
      ctx.lineTo(24, 1);
      ctx.lineTo(18, -5);
      ctx.lineTo(14, 0);
      ctx.lineTo(9, -11);
      ctx.lineTo(-8, -10);
      ctx.lineTo(-14, 8);
      ctx.closePath();
      ctx.fill();
    } else if (hairStyle === "sendo") {
      // Sendo's wild spiky Naniwa Tiger pompadour mane
      ctx.beginPath();
      ctx.moveTo(-20, 6);
      ctx.lineTo(-33, -8);
      ctx.lineTo(-23, -20);
      ctx.lineTo(-19, -35);
      ctx.lineTo(-5, -27);
      ctx.lineTo(7, -38);
      ctx.lineTo(20, -26);
      ctx.lineTo(26, -12);
      ctx.lineTo(14, -14);
      ctx.lineTo(2, -13);
      ctx.lineTo(-12, -8);
      ctx.lineTo(-15, 5);
      ctx.closePath();
      ctx.fill();
    }

    // Crisp white manga ink hair sheen streaks
    ctx.strokeStyle = "rgba(245, 240, 228, 0.55)";
    ctx.lineWidth = 1.8;
    ctx.beginPath();
    ctx.moveTo(-10, -20);
    ctx.lineTo(-2, -17);
    ctx.moveTo(4, -22);
    ctx.lineTo(11, -18);
    ctx.stroke();
  }

  function computeArmJoints(f, shoulderY, leanX) {
    const sy = shoulderY + 10;
    const bounce = Math.sin(f.animTime * 8) * 3;

    // Default tight Peek-a-Boo / boxing guard with natural near/far arm separation
    // Foreground (near) arm starts at shoulder -12; tucks at ribs with glove guarding cheek
    let frontElbowX = 2 + leanX * 0.35;
    let frontElbowY = sy + 32 + bounce;
    let frontGloveX = 24 + leanX * 0.35;
    let frontGloveY = sy - 12 + bounce;

    // Background (far) lead arm starts at shoulder +16 (behind torso); reaches out ahead
    let backElbowX = 28 + leanX * 0.4;
    let backElbowY = sy + 26 - bounce;
    let backGloveX = 46 + leanX * 0.4;
    let backGloveY = sy - 14 - bounce;

    // Mashiba iconic Hitman low-left lead arm
    if (f.config.id === "mashiba" && (f.state === "idle" || f.state === "walk")) {
      frontElbowX = 10;
      frontElbowY = sy + 44;
      frontGloveX = 38;
      frontGloveY = sy + 36;
      backElbowX = 26;
      backElbowY = sy + 20;
      backGloveX = 36;
      backGloveY = sy - 18;
    }

    if (f.state === "guard") {
      frontElbowX = 12;
      frontElbowY = sy + 20;
      frontGloveX = 28;
      frontGloveY = sy - 22;
      backElbowX = 28;
      backElbowY = sy + 18;
      backGloveX = 38;
      backGloveY = sy - 20;
    } else if (f.state === "weave") {
      frontElbowX = 10;
      frontElbowY = sy + 26;
      frontGloveX = 28;
      frontGloveY = sy - 10;
      backElbowX = 32;
      backElbowY = sy + 22;
      backGloveX = 46;
      backGloveY = sy - 10;
    } else if (f.state === "hitstun") {
      frontElbowX = -16;
      frontElbowY = sy + 28;
      frontGloveX = -2;
      frontGloveY = sy + 18;
      backElbowX = 18;
      backElbowY = sy + 26;
      backGloveX = 28;
      backGloveY = sy + 14;
    } else if (f.state === "victory") {
      frontElbowX = -18;
      frontElbowY = sy - 24;
      frontGloveX = -22;
      frontGloveY = sy - 74;
      backElbowX = 28;
      backElbowY = sy - 26;
      backGloveX = 34;
      backGloveY = sy - 76;
    } else if (f.state === "attack" && f.currentMove) {
      const m = f.currentMove;
      if (f.movePhase === "startup") {
        if (m === "liver" || m === "gazelle" || m === "smash") {
          frontElbowX = -14;
          frontElbowY = sy + 32;
          frontGloveX = -2;
          frontGloveY = sy + 42;
        } else if (m === "choppingRight") {
          frontElbowX = -12;
          frontElbowY = sy - 16;
          frontGloveX = -8;
          frontGloveY = sy - 46;
        } else {
          frontElbowX = 4;
          frontElbowY = sy + 24;
          frontGloveX = 16;
          frontGloveY = sy + 2;
        }
      } else if (f.movePhase === "active") {
        if (m === "jab") {
          frontElbowX = 58;
          frontElbowY = sy - 4;
          frontGloveX = 104;
          frontGloveY = sy - 14;
        } else if (m === "flickerJab") {
          // Whip-like extended Flicker Jab!
          const whip = Math.sin(f.animTime * 64) * 7;
          frontElbowX = 82;
          frontElbowY = sy + 4 + whip * 0.5;
          frontGloveX = 162;
          frontGloveY = sy - 12 + whip;
        } else if (m === "liver") {
          frontElbowX = 52;
          frontElbowY = sy + 34;
          frontGloveX = 94;
          frontGloveY = sy + 20;
        } else if (m === "gazelle" || m === "smash") {
          frontElbowX = 60;
          frontElbowY = sy + 4;
          frontGloveX = 104;
          frontGloveY = sy - 50;
        } else if (m === "joltCounter") {
          frontElbowX = 68;
          frontElbowY = sy - 6;
          frontGloveX = 126;
          frontGloveY = sy - 18;
        } else if (m === "choppingRight") {
          frontElbowX = 68;
          frontElbowY = sy - 14;
          frontGloveX = 122;
          frontGloveY = sy - 6;
        } else if (m === "dempsey") {
          const swing = Math.sin(f.animTime * 28);
          frontElbowX = 48 + Math.abs(swing) * 18;
          frontElbowY = sy + 14 + swing * 12;
          frontGloveX = 84 + Math.abs(swing) * 34;
          frontGloveY = sy - 12 + swing * 22;
          backElbowX = 32 - swing * 14;
          backElbowY = sy + 18 - swing * 10;
          backGloveX = 62 - swing * 26;
          backGloveY = sy - 2 - swing * 18;
        }
      } else if (f.movePhase === "recovery") {
        frontElbowX = 34;
        frontElbowY = sy + 20;
        frontGloveX = 56;
        frontGloveY = sy - 2;
      }
    }

    return {
      frontElbowX,
      frontElbowY,
      frontGloveX,
      frontGloveY,
      backElbowX,
      backElbowY,
      backGloveX,
      backGloveY,
    };
  }

  function drawPunchBrushSmear(ctx, sx, sy, gx, gy, moveKey, accent) {
    ctx.save();
    const isUpper = moveKey === "gazelle" || moveKey === "smash";
    const isBody = moveKey === "liver";
    const ctrlX = (sx + gx) * 0.5;
    const ctrlY = isUpper ? gy + 48 : isBody ? gy + 26 : (sy + gy) * 0.5 - 16;

    // Outer sumi ink brush arc
    ctx.strokeStyle = INK;
    ctx.globalAlpha = 0.72;
    ctx.lineWidth = moveKey === "dempsey" ? 18 : 13;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.quadraticCurveTo(ctrlX, ctrlY, gx, gy);
    ctx.stroke();

    // Inner bright paper/accent speed streak
    ctx.strokeStyle = moveKey === "dempsey" ? "#d92626" : moveKey === "joltCounter" ? accent : PAPER;
    ctx.globalAlpha = 0.85;
    ctx.lineWidth = 4;
    ctx.beginPath();
    ctx.moveTo(sx + 10, sy);
    ctx.quadraticCurveTo(ctrlX, ctrlY, gx, gy);
    ctx.stroke();
    ctx.restore();
  }

  function drawGlintStar(ctx, x, y, r) {
    ctx.beginPath();
    for (let i = 0; i < 8; i++) {
      const len = i % 2 === 0 ? r : r * 0.25;
      const a = (i * Math.PI) / 4;
      const px = x + Math.cos(a) * len;
      const py = y + Math.sin(a) * len;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
  }

  // =========================================================================
  // MANGA EFFECTS: TEARDROP SWEAT, JAGGED IMPACT BURSTS, KATAKANA SFX
  // =========================================================================
  function drawEffects(ctx, game) {
    // Jagged manga impact bursts
    for (const s of game.impactStars) {
      const alpha = Math.max(0, s.life / s.maxLife);
      ctx.save();
      ctx.globalAlpha = alpha;
      ctx.translate(s.x, s.y);
      ctx.rotate(s.rot);
      ctx.fillStyle = PAPER;
      ctx.strokeStyle = s.color;
      ctx.lineWidth = 3.5;
      ctx.beginPath();
      const spikes = 11;
      for (let i = 0; i < spikes * 2; i++) {
        const r = i % 2 === 0 ? s.radius * (1.25 - alpha * 0.3) : s.radius * 0.26;
        const angle = (i * Math.PI) / spikes;
        const px = Math.cos(angle) * r;
        const py = Math.sin(angle) * r;
        if (i === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    }

    // Velocity-aligned teardrop sweat arcs!
    for (const p of game.particles) {
      const alpha = Math.max(0, p.life / p.maxLife);
      ctx.save();
      ctx.globalAlpha = alpha;
      ctx.translate(p.x, p.y);
      const angle = Math.atan2(p.vy, p.vx);
      ctx.rotate(angle);
      ctx.fillStyle = p.color;
      ctx.strokeStyle = INK;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.moveTo(p.size * 2.2, 0);
      ctx.quadraticCurveTo(0, p.size * 0.9, -p.size * 1.4, 0);
      ctx.quadraticCurveTo(0, -p.size * 0.9, p.size * 2.2, 0);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    }

    // Hand-lettered Japanese Katakana + English Manga SFX Popups
    for (const pop of game.popups) {
      const alpha = Math.min(1, (pop.life / pop.maxLife) * 1.6);
      ctx.save();
      ctx.globalAlpha = alpha;
      ctx.translate(pop.x, pop.y);
      ctx.rotate(-0.12);

      const jpSize = Math.round(30 * pop.scale);
      ctx.font = `900 ${jpSize}px "Meiryo", "Yu Gothic", Impact, sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.lineWidth = 7;
      ctx.strokeStyle = "#ffffff";
      ctx.strokeText(pop.jpText, 0, 0);
      ctx.lineWidth = 3;
      ctx.strokeStyle = INK;
      ctx.strokeText(pop.jpText, 0, 0);
      ctx.fillStyle = pop.color;
      ctx.fillText(pop.jpText, 0, 0);

      if (pop.subText) {
        const subSize = Math.round(13 * pop.scale);
        ctx.font = `900 ${subSize}px Impact, "Arial Black", sans-serif`;
        ctx.lineWidth = 4;
        ctx.strokeStyle = "#ffffff";
        ctx.strokeText(pop.subText, 0, jpSize * 0.65);
        ctx.fillStyle = INK;
        ctx.fillText(pop.subText, 0, jpSize * 0.65);
      }
      ctx.restore();
    }
  }

  // Manga Shuchusen (radial ink focus lines)
  function drawShuchusen(ctx, W, H, color, alpha) {
    ctx.save();
    ctx.globalAlpha = alpha * 0.58;
    ctx.fillStyle = color;
    const cx = W / 2;
    const cy = H / 2;
    const count = 48;
    for (let i = 0; i < count; i++) {
      const angle = (i / count) * Math.PI * 2 + (Math.random() - 0.5) * 0.04;
      const innerR = 250 + Math.random() * 120;
      const outerR = 760;
      const spread = 0.009 + Math.random() * 0.008;
      ctx.beginPath();
      ctx.moveTo(cx + Math.cos(angle) * innerR, cy + Math.sin(angle) * innerR);
      ctx.lineTo(cx + Math.cos(angle - spread) * outerR, cy + Math.sin(angle - spread) * outerR);
      ctx.lineTo(cx + Math.cos(angle + spread) * outerR, cy + Math.sin(angle + spread) * outerR);
      ctx.closePath();
      ctx.fill();
    }
    ctx.restore();
  }

  // =========================================================================
  // UPPER-ARENA MANGA PANEL CUT-IN (KOMA) — stays cleanly ABOVE the fighters!
  // =========================================================================
  function drawMangaCutIn(ctx, W, H, cutIn) {
    const progress = 1 - cutIn.timer / cutIn.maxTimer;
    const slideIn = Math.min(1, progress * 9);
    const fadeOut = Math.min(1, cutIn.timer * 6);

    ctx.save();
    ctx.globalAlpha = fadeOut * 0.94;

    const bandH = 104;
    const cy = 158; // High in the dark arena ceiling, completely clear of the fighters!
    const offsetX = (1 - slideIn) * (cutIn.config.id === "ippo" ? -W : W);

    ctx.translate(offsetX, 0);

    // Sleek angled manga strip across the upper arena
    ctx.beginPath();
    ctx.moveTo(-20, cy - bandH / 2 + 12);
    ctx.lineTo(W + 20, cy - bandH / 2 - 12);
    ctx.lineTo(W + 20, cy + bandH / 2 - 12);
    ctx.lineTo(-20, cy + bandH / 2 + 12);
    ctx.closePath();

    ctx.save();
    ctx.clip();

    ctx.fillStyle = PAPER;
    ctx.fillRect(0, cy - bandH, W, bandH * 2);

    const img = portraits[cutIn.config.id];
    if (img && img.complete && img.naturalWidth > 0) {
      const targetW = W * 0.36;
      const targetH = (img.naturalHeight / img.naturalWidth) * targetW;
      const imgX = cutIn.config.id === "ippo" ? 28 : W - targetW - 28;
      const imgY = cy - targetH * 0.42;
      ctx.drawImage(img, imgX, imgY, targetW, targetH);
    }

    const isLeft = cutIn.config.id === "ippo";
    const textX = isLeft ? W * 0.66 : W * 0.34;
    ctx.fillStyle = "rgba(15, 15, 19, 0.90)";
    ctx.fillRect(isLeft ? W * 0.38 : 0, cy - bandH, W * 0.64, bandH * 2);

    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillStyle = "#ffffff";
    ctx.font = '900 32px "Meiryo", "Yu Gothic", Impact, sans-serif';
    ctx.fillText(cutIn.jpTitle, textX, cy - 12);

    ctx.fillStyle = cutIn.config.accentColor || "#d92626";
    ctx.font = '900 18px Impact, "Arial Black", sans-serif';
    ctx.fillText(cutIn.enTitle, textX, cy + 20);

    ctx.restore();

    ctx.strokeStyle = INK;
    ctx.lineWidth = 7;
    ctx.stroke();

    ctx.strokeStyle = "#ffffff";
    ctx.lineWidth = 2;
    ctx.stroke();

    ctx.restore();
  }

  // =========================================================================
  // MANGA HUD WITH INKED FIGHTER PORTRAITS
  // =========================================================================
  function drawHUD(ctx, W, H, game, pat) {
    const p = game.player;
    const o = game.opponent;

    // Top Center Round & Clock Plate
    drawSkewedPlate(ctx, W / 2, 46, 134, 68, INK, PAPER);
    ctx.save();
    ctx.fillStyle = "#f59e0b";
    ctx.font = '900 13px "Segoe UI", sans-serif';
    ctx.textAlign = "center";
    ctx.fillText(`ROUND ${game.round}/${game.maxRounds}`, W / 2, 28);

    const secs = Math.ceil(Math.max(0, game.roundTimer));
    const mm = Math.floor(secs / 60);
    const ss = String(secs % 60).padStart(2, "0");
    ctx.fillStyle = "#ffffff";
    ctx.font = '900 32px Impact, "Arial Black", sans-serif';
    ctx.fillText(`${mm}:${ss}`, W / 2, 60);

    if (game.difficulty === "hard") {
      drawSkewedPlate(ctx, W / 2, 92, 108, 20, "#d92626", PAPER);
      ctx.fillStyle = "#ffffff";
      ctx.font = '900 11px "Segoe UI", sans-serif';
      ctx.fillText("HARD MODE", W / 2, 96);
    }
    ctx.restore();

    // Left (Ippo) HUD with inked portrait
    drawFighterHUD(ctx, 20, 14, 366, p, false, game.time, pat);

    // Right (Opponent) HUD with inked portrait
    drawFighterHUD(ctx, W - 20 - 366 - 72, 14, 366, o, true, game.time, pat);
  }

  function drawFighterHUD(ctx, x, y, barWidth, f, alignRight, time, pat) {
    ctx.save();
    const portSize = 64;
    const portX = alignRight ? x + barWidth + 8 : x;
    const barX = alignRight ? x : x + portSize + 8;

    // Inked Portrait Box
    ctx.fillStyle = PAPER;
    ctx.fillRect(portX, y, portSize, portSize);
    const img = portraits[f.config.id];
    if (img && img.complete && img.naturalWidth > 0) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(portX, y, portSize, portSize);
      ctx.clip();
      // Center-crop portrait nicely into square
      const scale = Math.max(portSize / img.naturalWidth, portSize / img.naturalHeight) * 1.15;
      const dw = img.naturalWidth * scale;
      const dh = img.naturalHeight * scale;
      ctx.drawImage(img, portX + (portSize - dw) / 2, y + (portSize - dh) / 2, dw, dh);
      ctx.restore();
    }
    ctx.strokeStyle = PAPER;
    ctx.lineWidth = 4;
    ctx.strokeRect(portX, y, portSize, portSize);
    ctx.strokeStyle = INK;
    ctx.lineWidth = 2.5;
    ctx.strokeRect(portX, y, portSize, portSize);

    // Name + JP Name
    ctx.font = '900 18px Impact, "Arial Black", sans-serif';
    ctx.fillStyle = PAPER;
    ctx.strokeStyle = INK;
    ctx.lineWidth = 4;
    ctx.textAlign = alignRight ? "right" : "left";
    const nameX = alignRight ? barX + barWidth : barX;
    ctx.strokeText(f.config.name, nameX, y + 14);
    ctx.fillText(f.config.name, nameX, y + 14);

    // 3 Knockdown circles
    for (let i = 0; i < 3; i++) {
      const dotX = alignRight ? barX + 10 + i * 18 : barX + barWidth - 10 - i * 18;
      ctx.beginPath();
      ctx.arc(dotX, y + 9, 6, 0, Math.PI * 2);
      ctx.fillStyle = i < f.knockdowns ? "#d92626" : "#27272f";
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.strokeStyle = PAPER;
      ctx.stroke();
    }

    // HP Bar (ink-framed + delayed combo damage trail + halftone sheen)
    const hpRatio = Math.max(0, f.hp / f.maxHp);
    const trailRatio = Math.max(hpRatio, Math.min(1, (f.hpTrail !== undefined ? f.hpTrail : f.hp) / f.maxHp));
    const hpY = y + 22;
    const hpH = 22;
    ctx.fillStyle = "#18181f";
    ctx.fillRect(barX, hpY, barWidth, hpH);

    // Delayed bright combo damage trail
    if (trailRatio > hpRatio + 0.002) {
      const trailW = barWidth * trailRatio;
      const trailX = alignRight ? barX + (barWidth - trailW) : barX;
      ctx.fillStyle = "#fde047";
      ctx.fillRect(trailX, hpY, trailW, hpH);
    }

    const hpFillW = barWidth * hpRatio;
    const hpFillX = alignRight ? barX + (barWidth - hpFillW) : barX;
    ctx.fillStyle = hpRatio < 0.28 ? "#ef4444" : alignRight ? "#e2e8f0" : "#d92626";
    ctx.fillRect(hpFillX, hpY, hpFillW, hpH);
    ctx.fillStyle = pat.toneLight;
    ctx.fillRect(hpFillX, hpY, hpFillW, hpH);
    ctx.strokeStyle = PAPER;
    ctx.lineWidth = 2;
    ctx.strokeRect(barX, hpY, barWidth, hpH);

    // Stamina Bar
    const stRatio = Math.max(0, f.stamina / f.maxStamina);
    const stY = hpY + hpH + 5;
    const stH = 9;
    ctx.fillStyle = "#18181f";
    ctx.fillRect(barX, stY, barWidth, stH);
    const stFillW = barWidth * stRatio;
    ctx.fillStyle = "#f59e0b";
    ctx.fillRect(alignRight ? barX + (barWidth - stFillW) : barX, stY, stFillW, stH);
    ctx.strokeStyle = INK;
    ctx.lineWidth = 2;
    ctx.strokeRect(barX, stY, barWidth, stH);

    // Fighting Spirit / Dempsey Roll Gauge (Player)
    if (!alignRight) {
      const spY = stY + stH + 6;
      const spH = 13;
      const spW = barWidth * 0.64;
      const spRatio = Math.max(0, Math.min(1, f.spirit / 100));
      const ready = f.spirit >= 100;

      ctx.fillStyle = "#18181f";
      ctx.fillRect(barX, spY, spW, spH);

      const pulse = ready ? 0.65 + 0.35 * Math.sin(time * 15) : 1;
      ctx.fillStyle = ready ? `rgba(250, 204, 21, ${pulse})` : "#22c55e";
      ctx.fillRect(barX, spY, spW * spRatio, spH);

      ctx.strokeStyle = ready ? "#facc15" : PAPER;
      ctx.lineWidth = 2;
      ctx.strokeRect(barX, spY, spW, spH);

      ctx.font = '900 12px "Segoe UI", sans-serif';
      ctx.textAlign = "left";
      ctx.fillStyle = ready ? "#facc15" : PAPER;
      ctx.fillText(ready ? "DEMPSEY READY! [U]" : `SPIRIT ${Math.floor(f.spirit)}%`, barX + spW + 8, spY + 11);
    }

    ctx.restore();
  }

  function drawComboCounters(ctx, W, game) {
    if (game.player.comboDisplay >= 2) {
      drawSingleCombo(ctx, 130, 148, game.player.comboDisplay, "#d92626");
    }
    if (game.opponent.comboDisplay >= 2) {
      drawSingleCombo(ctx, W - 130, 148, game.opponent.comboDisplay, "#0ea5e9");
    }
  }

  function drawSingleCombo(ctx, x, y, hits, accent) {
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(-0.07);
    ctx.font = '900 44px Impact, "Arial Black", sans-serif';
    ctx.textAlign = "center";
    ctx.lineWidth = 7;
    ctx.strokeStyle = INK;
    ctx.strokeText(`${hits} HIT`, 0, 0);
    ctx.fillStyle = accent;
    ctx.fillText(`${hits} HIT`, 0, 0);

    ctx.font = '900 15px Impact, "Arial Black", sans-serif';
    ctx.lineWidth = 4;
    ctx.strokeText("COMBO!", 0, 22);
    ctx.fillStyle = PAPER;
    ctx.fillText("COMBO!", 0, 22);
    ctx.restore();
  }

  // Street Fighter 6-inspired Live 60fps Frame Data Meter!
  function drawFrameDataMeter(ctx, W, H, game) {
    const panelW = 760;
    const panelH = 56;
    const x = (W - panelW) / 2;
    const y = H - panelH - 8;

    ctx.save();
    ctx.fillStyle = "rgba(15, 15, 19, 0.92)";
    ctx.strokeStyle = PAPER;
    ctx.lineWidth = 2;
    ctx.fillRect(x, y, panelW, panelH);
    ctx.strokeRect(x, y, panelW, panelH);

    // Left: Last move's frame data & +/- Advantage
    const info = game.lastFrameData;
    ctx.font = '800 12px "Consolas", monospace';
    ctx.textAlign = "left";
    ctx.fillStyle = PAPER;
    if (info) {
      const sign = info.advantageF > 0 ? "+" : "";
      const advColor = info.advantageF > 0 ? "#4ade80" : info.advantageF < 0 ? "#f87171" : "#e2e8f0";
      ctx.fillText(`${info.name}  S:${info.startupF}F  A:${info.activeF}F  R:${info.recoveryF}F`, x + 12, y + 20);
      ctx.fillStyle = advColor;
      const safety = info.outcome === "BLOCK" && info.advantageF <= -6 ? " (UNSAFE!)" : "";
      ctx.fillText(`ON ${info.outcome}: ${sign}${info.advantageF}F${safety}`, x + 12, y + 40);
    } else {
      ctx.fillStyle = "#94a3b8";
      ctx.fillText("FRAME METER (60FPS) — Land/block a hit", x + 12, y + 22);
      ctx.fillText("Cyan:Start Red:Act Blue:Rec Gold:Stun", x + 12, y + 40);
    }

    // Right: Rolling 48-frame state timeline for P1 (top) and CPU (bottom)
    const barX = x + 355;
    const cellW = 8;
    const colors = {
      idle: "#27272f",
      startup: "#38bdf8",
      active: "#ef4444",
      recovery: "#3b82f6",
      hitstun: "#facc15",
      blockstun: "#94a3b8",
      weave: "#22c55e",
    };

    ctx.font = '800 10px "Consolas", monospace';
    ctx.fillStyle = PAPER;
    ctx.fillText("IPPO", barX - 32, y + 20);
    ctx.fillText("RIVAL", barX - 36, y + 42);

    const pHist = game.player.frameHistory;
    const oHist = game.opponent.frameHistory;
    for (let i = 0; i < 48; i++) {
      ctx.fillStyle = colors[pHist[i] || "idle"];
      ctx.fillRect(barX + i * cellW, y + 10, cellW - 1, 14);

      ctx.fillStyle = colors[oHist[i] || "idle"];
      ctx.fillRect(barX + i * cellW, y + 30, cellW - 1, 14);
    }

    ctx.restore();
  }

  function drawDownOverlay(ctx, W, H, game) {
    const ds = game.downState;
    ctx.save();

    if (ds.count > 0) {
      ctx.font = '900 138px Impact, "Arial Black", sans-serif';
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.lineWidth = 11;
      ctx.strokeStyle = INK;
      ctx.strokeText(String(ds.count), W / 2, H / 2 - 42);
      ctx.fillStyle = ds.count >= 8 ? "#d92626" : PAPER;
      ctx.fillText(String(ds.count), W / 2, H / 2 - 42);
    }

    if (ds.fighter === game.player && game.player.knockdowns < 3) {
      const barW = 320;
      const barH = 26;
      const bx = W / 2 - barW / 2;
      const by = H / 2 + 56;

      drawSkewedPlate(ctx, W / 2, by + 13, barW + 44, 72, PAPER, INK);
      ctx.fillStyle = INK;
      ctx.font = '900 16px "Segoe UI", sans-serif';
      ctx.textAlign = "center";
      ctx.fillText("MASH [SPACE] OR [J] TO GET UP!", W / 2, by - 4);

      ctx.fillStyle = "#18181f";
      ctx.fillRect(bx, by + 10, barW, barH);
      ctx.fillStyle = "#d92626";
      ctx.fillRect(bx, by + 10, barW * (game.player.downRecoverProgress / 100), barH);
      ctx.strokeStyle = INK;
      ctx.lineWidth = 3;
      ctx.strokeRect(bx, by + 10, barW, barH);
    }

    ctx.restore();
  }

  function drawBanner(ctx, W, H, banner) {
    ctx.save();
    const t = Math.min(1, banner.timer * 3);
    ctx.globalAlpha = t;
    drawSkewedPlate(ctx, W / 2, H / 2 - 12, 540, 88, INK, banner.color);
    ctx.fillStyle = "#ffffff";
    ctx.font = '900 50px Impact, "Arial Black", sans-serif';
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(banner.text, W / 2, H / 2 - 10);
    ctx.restore();
  }

  function drawSkewedPlate(ctx, cx, cy, w, h, fill, border) {
    ctx.save();
    ctx.translate(cx, cy);
    ctx.transform(1, 0, -0.18, 1, 0, 0);
    ctx.fillStyle = fill;
    ctx.strokeStyle = border;
    ctx.lineWidth = 4;
    ctx.fillRect(-w / 2, -h / 2, w, h);
    ctx.strokeRect(-w / 2, -h / 2, w, h);
    ctx.restore();
  }

  return {
    drawScene,
  };
})();
