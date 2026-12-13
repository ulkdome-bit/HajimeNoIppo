# Hajime no Ippo — Korakuen Hall Boxing (Native Rust 2D Fighting Game)

A 60fps 2D anime/manga boxing fighting game inspired by *Hajime no Ippo*, built in Rust (`macroquad` + `rodio` + Win32 `XInput`/`WinMM`) with **GGPO-style UDP Rollback Netcode**, **High/Body Guard + Clinch mixups**, **Weave-Cancel combo extensions**, **Training Mode**, **Local 2P**, **Frame-Input Replays**, and **Automatic GitHub Updates**.

## Playable Roster
- **Ippo Makunouchi** — Peek-a-Boo In-Fighter (`Liver Blow`, `Gazelle Punch`, Super: `Dempsey Roll`)
- **Ichiro Miyata** — Counter Specialist (`Body Counter`, `Jolt Counter`, Super: `Red Lightning`)
- **Ryo Mashiba** — Hitman Style Zoner (`Flicker Jab`, `Whip Upper`, `Chopping Right`, Super: `Reaper Barrage`)
- **Takeshi Sendo** — The Naniwa Tiger (`Tiger Body`, Armored `Smash`, Super: `Tiger Smash`)

## Building from Source (Windows)
```powershell
cd native
cargo build --release
```
The compiled executable is output to `native/target/release/HajimeNoIppo.exe` (keep the `assets/` folder next to it).

## Releasing Updates (Auto-Updater)
Run `.\publish_release.ps1 -Version "1.0.1" -Notes "Patch notes here"` to bump the version, build, package `HajimeNoIppo_Release.zip`, commit, tag, and push to GitHub. Players on older versions will automatically be prompted to update on launch.
