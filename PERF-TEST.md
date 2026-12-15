# iOS measurement build (step 0)

This is a **test fork** of [Zeebx](https://github.com/ZeebxTeam/zeebx-emu) (GPL-2.0-or-later). It is
the normal iOS app with one addition: it measures where each second of play goes, so we know
*why* the iOS version is slower than desktop before changing anything.

On iOS the ARM core is an interpreter (no JIT) and the 3D fill is done on the CPU (no GPU). Either
one could be the bottleneck. This build tells us which, on a real device.

## Install

1. Open the latest **Release** of this repository and download `zeebx-ios-perf.zip`.
2. Unzip it and install `zeebx-ios.ipa` with AltStore or SideStore, as you would the normal Zeebx
   IPA. It has the same bundle identifier, so it **replaces** an installed Zeebx. Your ROMs, saves
   and settings stay.
3. (Mac only) `zeebx-ios-perf-simulator.zip` is the same app for the iOS Simulator.

## Test

For each game you try:

1. Open the game and **play normally for at least 60 seconds**: menus, then real gameplay (3D
   scenes matter most).
2. A line appears at the bottom of the screen, refreshed every 2 seconds:

   ```
   ARM 41% · BREW 9% · FILL 33% · BGRA 2% · UI 15% | 78% 24fps 38.2M/s
   ```

   | Label | Meaning |
   |---|---|
   | `ARM` | the interpreter running the game's code |
   | `BREW` | the emulated system services (2D drawing, sound, files, GL geometry) |
   | `FILL` | the software 3D fill: triangles becoming pixels |
   | `BGRA` | converting the frame for the screen |
   | `UI` | everything outside the core: UIKit drawing and waiting for the next screen refresh |
   | `78%` | speed compared to the real console (100% = full speed) |
   | `24fps` | frames per second |
   | `38.2M/s` | millions of ARM instructions executed per second |

   A screenshot of that line during gameplay is already useful.
3. Optional: hold **fast-forward** for 10–20 seconds. That shows the maximum the device can do.

Good games to try: one 2D game, and one or two 3D games (Quake, Need for Speed Carbon, Action
Hero 3D…).

## Send back the results

Everything is also written to a file: open the **Files** app → *On My iPhone* → **Zeebx** →
`zeebx-perf.csv`. Share that file (attach it to an issue, or by email). It contains the device
model, the iOS version and one line every 2 seconds per game. No personal data.

## What happens next

- If `FILL` (plus `BREW`) dominates: the next step is drawing on the GPU on iOS. The core already
  has a GPU renderer (used on desktop, Libretro and Vita) that only needs an iOS OpenGL ES context.
- If `ARM` dominates: the next step is a faster interpreter (decoding each block of code once
  instead of every instruction every time), or a JIT for sideloaded installs.
- If `UI` is large while speed is below 100%: the frame presentation on the Swift side is the
  problem.

## What changed in the code

The changes are small and off by default (cargo feature `perf`):

- `src/perf.rs`: exclusive time per category (nested scopes charge their own time, not their
  parent's).
- `src/machine/mod.rs`: `Arm` around `CpuBackend::run`, `Api` around the BREW dispatch.
- `src/video/rasterizer.rs`: `Raster` around the fill, the clear and the RGB565 export.
- `frontends/ios/src/perf_report.rs`: the CSV and the on-screen line. `game.rs` and `lib.rs` call it.
- `frontends/ios/build.sh`: `ZEEBX_IOS_FEATURES=perf` adds the feature.
- `.github/workflows/ios-perf.yml`: the build and the release. The upstream workflows were removed
  from this fork only, so they do not run here.

The instrument's own cost is in the CSV (`instrument_pct`): each scope reads the clock twice, and
the clock cost is measured on the device at startup.
