# PS1 light-gun games with a mouse in RetroArch on iPad

Not part of Zeebx: notes from the same tester, kept here because they came up while testing this
fork on iOS. The question was whether a physical mouse can aim in PS1 light-gun games on iPad.
Instead of adding it to another emulator, RetroArch, which already supports it, was tried.

## Result

Tested by [ShyTalk1983](https://github.com/Laurent-67370/zeebx-ios/issues/1) with **Time Crisis**:
**it works.** The PS1 cores in RetroArch emulate the Namco GunCon, and RetroArch aims it with the
mouse. To set it up: load the game, then Quick Menu → Controls → Port 1 Controls → Device Type:
GunCon.

## Settings that fixed the quirks

Confirmed by the tester on iPad:

| Quirk | Fix |
|---|---|
| The crosshair drifted from the aim | Use the **PCSX ReARMed** core, and turn on RetroArch's **auto mouse grab** and **game mode**: the cursor stays where you aim. |
| The right mouse button did not hide/reload | Bind the GunCon side button to the right mouse button. It only worked when set in RetroArch's **main input settings** (Settings → Input → Port 1 Controls), not in the per-game controls. |
| The iPadOS Dock popped up at the bottom of the screen | Fixed by the same mouse grab. |

Two general tips: core option changes may need a game restart (Quick Menu → Restart), and binds
set in the Quick Menu are lost on quit unless saved (Quick Menu → Controls → Save Game Remap File).

## NES Zapper games (Duck Hunt)

Partly working. Depending on the NES core, the cursor moves too fast, only moves left and right,
or moves fine but left click doesn't shoot. The "too fast" core is playable. Not looked into further.
