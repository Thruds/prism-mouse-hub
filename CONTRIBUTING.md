# Contributing to Prism Hub

English and Japanese reports are welcome. 日本語での報告も歓迎します。

## Report a compatibility issue

Use the [device issue form](https://github.com/Thruds/prism-mouse-hub/issues/new/choose). Include the exact model, connection, firmware if known, Windows build and commit. Describe the expected value, last reading and actual result. For a keyboard, include the layout. If a write failed, stop before retrying. Remove serial numbers, usernames and personal macros. Do not upload complete USB captures or profile dumps.

## Where to look

| Area | Modules |
| --- | --- |
| Mouse transport and onboard buttons | [device.rs](src/device.rs), [mousebind.rs](src/mousebind.rs) |
| Headset levels and EQ | [headset.rs](src/headset.rs), [eq.rs](src/eq.rs), [audio.rs](src/audio.rs) |
| Keyboard settings, key tables and macros | [keyboard.rs](src/keyboard.rs), [keytable.rs](src/keytable.rs), [k70extras](src/k70extras) |
| Window, navigation and tray | [main.rs](src/main.rs), [shell.rs](src/shell.rs), [tray.rs](src/tray.rs) |

## Test a change

Use the [Windows build instructions](README.md#build-on-windows-x64). Run `cargo +1.95.0-x86_64-pc-windows-msvc test --locked --release`. Add a test with synthetic data for changes to report parsing, checksums, key mapping or EQ values. Check that unrelated settings survive an edit.

Keep hardware and Windows input tests marked `#[ignore]`. Never run the full ignored suite unattended. For example, `authorized_f12_save` overwrites the active keyboard profile’s F12 recording. Some tests emit input or reconnect devices. Read the individual test and record the original state before any deliberate hardware test.

In a pull request, describe the affected model and behavior, commands run and any untested hardware. Keep changes to USB writes separate from cosmetic edits so reviewers can check byte ranges and readback independently.
