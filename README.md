# Hajime no Ippo — Korakuen Hall Boxing

A 60 FPS native 2D anime/manga boxing fighting game inspired by *Hajime no Ippo*, built in Rust (`macroquad` + `rodio` + Win32 `XInput`/`WinMM`).

Features **GGPO-style UDP Rollback Netcode**, **6 asymmetric playable boxers**, an **Interactive 10-Lesson Kamogawa Gym Tutorial**, **12 Combo Trials with live AI Demo Playback**, **Training Mode with Dummy Record/Playback**, **Local 2P**, **Frame-Input Replays**, **3 Stages**, **Looping 150 BPM Boxing BGM**, and an **In-Game GitHub Auto-Updater**.

---

## Download & Play (Windows)
1. Grab the latest `HajimeNoIppo_Release.zip` from the [**Releases**](https://github.com/ulkdome-bit/HajimeNoIppo/releases/latest) page.
2. Extract the zip (keep `HajimeNoIppo.exe` and the `assets/` folder together) and launch `HajimeNoIppo.exe`.
3. When a new version is published, the game automatically checks GitHub Releases on launch and lets you update in one click.

---

## Playable Roster (6 Asymmetric Boxers)

Every boxer has custom movement/weave physics, a **Signature Trait**, and an **exclusive combo rule** so no two characters share the same gameplan:

| Boxer | Archetype | Signature Trait | Exclusive Combo Rule | Super (100% Spirit) |
|---|---|---|---|---|
| **Ippo Makunouchi** | Peek-a-Boo In-Fighter | **Engine Rev** — Weave slip revs engine (`+15%` heavy/Super dmg, `+18%` step-in); reduced block pushback | **Body ↔ Overhead Blender** (`Liver Blow ↔ Gazelle Punch`) | `Dempsey Roll` |
| **Ichiro Miyata** | Counter Specialist | **Lightning Jolt** — `1.65×` Counter dmg + Stamina/Spirit refund; fastest backstep | **Speed-Skip & Reverse Counter** (`Jab → Jolt Counter → Body Counter`) | `Red Lightning` |
| **Ryo Mashiba** | Hitman Zoner | **Reaper Flicker ×3** — Extra guard dmg & pushback on long-range Flickers | **Free-Form High/Low Whip** (3-hit `Flicker ↔ Low Flicker` on hit or block) | `Reaper Barrage` |
| **Takeshi Sendo** | Naniwa Tiger Brawler | **Tiger Bloodlust** — `1.5×` guard crush & chip; `<40% HP` boosts dmg & Smash speed | **Corner Rope-Bounce Double-Smash** (`Smash [RB] → Tiger Body → Smash`) | `Tiger Smash` |
| **Volg Zangief** | Technical Hybrid | **White Fang Trap** — `Wolf Upper` cancels on block; **Precision Guard** (`0` chip, `+Stam/Spirit`) | **Reverse-Beat Cancels** (cancel downward `White Fang → Body Jab`) | `White Fang Barrage` |
| **Mamoru Takamura** | World Champion Heavyweight | **Champion Might** — **2-hit armor** on `Champ Cross`, massive clinch shove | **Clinch-Peel Starter** (`Clinch` cancels directly into `Champ Body`) | `World Champ Upper` |

---

## Core Combat Mechanics
- **High Guard / Body Guard / Overhead / Clinch Mixups:** Hold **Guard** for Mids & Overheads; hold **Down + Guard** for Body blows; **Clinch** breaks both guards (`+7f` advantage).
- **Boxing Feints:** Press **Guard** during frames `2–7` of a Medium or Heavy startup to fake the punch (`6` Stamina) and bait weaves or counters.
- **Spirit Step Cancel (`-25%` Spirit):** Weave-cancel a connected Medium or Heavy with `>= 25%` Spirit (`0` Stamina cost, `+4f` bonus hitstun) for combo extensions, corner carry, or mixup resets.
- **Corner Rope Bounce:** Landing a Heavy in the corner rebounds the opponent off the ropes (`+10f` stun, once per combo) with physics-animated flexing ring ropes.
- **Heavy Counter Stagger & Cross-Counter Clashes:** Countering with a Medium/Heavy triggers a `+8f` close-range stagger; simultaneous active strikes trigger a dramatic **Cross-Counter** zoom.
- **Balanced Boxing Pacing:** 45-second rounds (3 rounds, `+25%` corner HP recovery between rounds), 3-knockdown T.K.O. rule, blockable Supers with a `50%` minimum combo scaling floor, and Japanese katakana impact SFX.

---

## Game Modes
- **Tournament Mode & 1P vs. CPU:** Normal and **Hard Mode** (Hard AI utilizes Feints, Spirit Step, asymmetric reverse-cancels, and optimal combos).
- **Online Versus (UDP Rollback Netcode):** Host/Join over UDP (`7777`) with configurable input delay, live ping/rollback HUD, join timeout/cancel, persistent `SET: X - Y` scoreboard, and True Online Rematch with `[TAB]` boxer swap.
- **Local 2P Versus:** 2nd XInput controller or P2 keyboard (`Arrows` + `N/M/,/.`) with persistent Set Scoreboard.
- **Tutorial (Kamogawa Gym):** Interactive **10-lesson** mode that teaches every fundamental and advanced mechanic and verifies live execution.
- **Combo Trials (12 Trials):** Dedicated **6×2 Trial Select Screen** with 2 trials per boxer (**Trial 1: Confirm/Style** & **Trial 2: Max Punish**) plus **`[E] WATCH EXAMPLE`** live AI demo playback.
- **Training Mode:** Dummy guard/CPU modes (`[1]`), Auto-Spirit (`[2]`), **Dummy Record (`[3]`) & Loop Playback (`[4]`)**, Input History, Move List (`[M]`), and Frame Data & Hitboxes (`[F]`).
- **Watch Replays:** Save and play back deterministic frame-by-frame matches (offline & online).
- **3 Selectable Stages (`[T]` on Character Select):** Korakuen Hall, Kamogawa Gym, and Osaka Arena.

---

## Default Controls (Rebindable in Settings)

| Action | Keyboard (P1) | Gamepad (XInput) |
|---|---|---|
| Move / Crouch | `A` / `D` / `S` | Left Stick / D-Pad |
| Light / Low Light | `J` / `S + J` | `X` / `Down + X` |
| Medium | `K` | `Y` |
| Heavy | `L` | `B` |
| Weave / Spirit Step | `Space` | `A` |
| Guard / Body Guard / Feint | `Left Shift` | `LT` |
| Clinch Break | `G` (or `J + K`) | `LB` |
| Super (100% Spirit) | `I` | `RT` |
| Frame Data & Hitboxes | `F` | — |
| Pause / Menu | `Esc` | `Start` |

---

## Building from Source (Windows)
```powershell
cd native
cargo test
cargo build --release
```
The compiled executable is output to `native/target/release/HajimeNoIppo.exe` (keep the `assets/` folder next to it).

## Releasing Updates
Pushing any version tag (`v*`, e.g. `git tag v1.9.5 && git push origin main --tags`) automatically triggers `.github/workflows/release.yml` to test, build on Windows, package `HajimeNoIppo_Release.zip`, and publish a GitHub Release for the in-game auto-updater.
