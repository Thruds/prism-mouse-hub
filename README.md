# Prism Hub

[日本語の使い方](README.ja.md) · [Contributing](CONTRIBUTING.md) · [Report a device issue](https://github.com/Thruds/prism-mouse-hub/issues/new/choose)

Prism Hub is a Windows desktop app for setting up a Logitech mouse, an ASTRO headset and a CORSAIR keyboard in one place. It talks to the devices over USB and to Windows audio endpoints. G HUB and iCUE can stay closed. The interface is in Japanese.

![K70 MAX RGB](docs/k70-rgb.png)

K70 MAX per-key lighting editor running under Wine with no keyboard connected.

## Check your hardware

| Device | USB VID:PID | What you can change |
| --- | --- | --- |
| PRO X SUPERLIGHT 2 | `046D:C09B` wired or `046D:C54D` LIGHTSPEED receiver, slot 1 | Horizontal and vertical DPI, lift-off distance, polling rate and five button assignments |
| ASTRO A50 X | `046D:0B0B` USB base station | Playback and microphone EQ (10 bands each), sidetone, base brightness and Windows endpoint volume |
| CORSAIR K70 MAX | `1B1C:1BC0` USB | Per-key actuation and reset points, rapid trigger, lighting and macros. The key map uses the Japanese (JIS) layout. |

Check **Device Manager → Properties → Details → Hardware Ids** for the VID and PID. Other firmware versions and keyboard layouts may behave differently. This is an independent project. The manufacturers do not sponsor it.

## Build on Windows x64

Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++** and a Windows SDK, then install [Rust via rustup](https://rustup.rs/). Run these commands in PowerShell with Git installed.

```powershell
git clone https://github.com/Thruds/prism-mouse-hub.git
cd prism-mouse-hub
rustup toolchain install 1.95.0-x86_64-pc-windows-msvc --profile minimal
cargo +1.95.0-x86_64-pc-windows-msvc test --locked --release
cargo +1.95.0-x86_64-pc-windows-msvc build --locked --release
.\target\release\prism-mouse.exe
```

The default tests skip hardware and OS input tests. Keep them skipped for routine builds. If Japanese text appears as squares, install Japanese supplemental fonts in Windows.

## First session

1. Connect the device and close other settings tools. Press **Ctrl+1** for the mouse, **Ctrl+2** for the headset or **Ctrl+3** for the keyboard.
2. Press **F5** (再読み込み) to read the current values. The left panel (読み取り値) shows the last reading. Reloading can discard pending edits. Record your original settings before making changes.
3. Start with one change. **適用** means Apply. Mouse mode changes and keyboard switches can take effect immediately. A keyboard polling rate change briefly reconnects the keyboard. Reload to check the result.
4. Closing the window sends the app to the tray. Right-click the blue **P** and select **完全に終了** to quit.

### Macros and local files

PC macros run while Prism Hub is open, including in the tray. The original trigger key still reaches the foreground app. Try a harmless sequence in an empty text editor first. Saving to the keyboard replaces an existing recording on the active profile and persists after exit. Keep a copy of the original sequence.

The app stores PC macros in `k70-macros.json` and the last applied palette in `k70-jis.rgb` under `%LOCALAPPDATA%\Prism Hub`. Keep personal macros out of issue reports.

## Development

For a device report, include your Windows version, build commit, connection type and what you saw before and after reloading. [The contributor guide](CONTRIBUTING.md) maps each device to its Rust modules and explains how to test without writing to hardware.

## License

Prism Hub’s original source code is available under the [MIT License](LICENSE). See [third-party materials](THIRD_PARTY.md) for the WorkOS artwork, dependencies and protocol references.
