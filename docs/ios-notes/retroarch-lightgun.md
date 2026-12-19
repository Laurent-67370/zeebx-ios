# PS1 light-gun games with a mouse in RetroArch on iPad

Not part of Zeebx: notes from the same tester, kept here because they came up while testing this
fork on iOS. The question was whether a physical mouse can aim in PS1 light-gun games on iPad.
Instead of adding it to another emulator, RetroArch, which already supports it, was tried.

## Result

Tested by [ShyTalk1983](https://github.com/Laurent-67370/zeebx-ios/issues/1) with **Time Crisis**:
**it works.** The PS1 cores in RetroArch emulate the Namco GunCon, and RetroArch aims it with the
mouse. To set it up: load the game, then Quick Menu → Controls → Port 1 Controls → Device Type:
GunCon.

## Quirks seen, and settings to try

These suggestions have **not been tested yet**.

| Quirk | What to try |
|---|---|
| After calibration, the crosshair drifts past the aim towards the left and right edges | Settings → Video → Scaling: Aspect Ratio "Core provided", Integer Scale off; overscan cropping off in the core options. PCSX ReARMed has GunCon adjust and ratio options for X and Y in its core options. |
| The right mouse button does not hide/reload | Time Crisis hides with a GunCon side button: Settings → Input → Port 1 Controls, bind "Gun Aux A" (or "Aux B") to the right mouse button. |
| Moving the mouse to the bottom of the screen brings up the iPadOS Dock | RetroArch's "Grab Mouse" hotkey (Settings → Input → Hotkeys); otherwise Guided Access (Settings → Accessibility) keeps the iPad in the app. |

Other cores tried did not get past the calibration screen, though they have crosshair offset
options.
