Zeebx 0.8.0 for iOS and iPadOS, with fixes that make several games work on iPhone and iPad.

## Fixed

- **Resident Evil 4** starts and plays. It stopped right away with "Did not open: stopped before starting".
- **Quake 2**: the levels are no longer black.
- **Quake** and **Ridge Racer**: the controller works properly again (sticks, menus).
- Other games that use the same processor instructions may work better too.

These games already worked on PC and Android. On iPhone and iPad, Zeebx can't use the same processor emulation (iOS doesn't allow it), and the one it uses instead had bugs. They are fixed here and have been sent to the Zeebx team: [ZeebxTeam/zeebx-emu#154](https://github.com/ZeebxTeam/zeebx-emu/pull/154). Once an official Zeebx release includes them, use the official one again.

Tested on an iPad by ShyTalk1983, thanks!

## Install

- `zeebx-ios.zip` contains the `.ipa`: install it with AltStore or SideStore.
- It replaces the official Zeebx app if you have it; your games, saves and settings are kept.
- `zeebx-ios-simulator.zip` is for the Xcode Simulator only.

## Known issue

- Ridge Racer shows a grey dot instead of its icon in the game list.
