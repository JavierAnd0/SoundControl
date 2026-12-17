# SoundControl

A menu bar audio control app for macOS, written in Rust ([egui](https://github.com/emilk/egui)).

- Volume, mute and output device for every app that plays sound
- Effects on the whole Mac or on one app: 10-band EQ (23 presets), headphone EQ (AutoEq profiles), balance, Volume Overdrive up to 400 %, Boost, and any installed Audio Unit effect (with its own window when it has one)
- Send an app to another output, or play through several outputs at once (output groups)
- Scenes (saved setups), favorite apps, Timed Mute, per-device nicknames, max volume and preferred device order
- Bluetooth and AirPlay devices from the menu, volume keys that control SoundControl, mic mute indicator
- `soundcontrol://` links for the Shortcuts app, Terminal, Raycast or Alfred

With no effect on, the Mac's audio plays untouched: SoundControl only processes it while something needs it.

## Install

Requires macOS 14.2 or later (it uses Core Audio process taps).

1. Download `SoundControl-x.y.z.zip` from the [latest release](https://github.com/JavierAnd0/SoundControl/releases/latest).
2. Unzip it and move **SoundControl.app** to your **Applications** folder.
3. Open it. The builds aren't notarized by Apple, so the first time macOS blocks it:
   - macOS 15 or later: click **Done**, then open **System Settings › Privacy & Security**, scroll down to the message about SoundControl and click **Open Anyway**.
   - macOS 14: Control-click SoundControl, choose **Open**, then **Open** again.
4. SoundControl lives in the **menu bar** (no Dock icon). Click its icon to open the panel; right-click it for Scenes, Audio Devices and Quit.

### Permissions

macOS asks for these the first time a feature needs them. Gear › Permissions… shows their state.

- **System Audio Recording** (required for effects and per-app control): asked the first time something needs processing.
- **Accessibility** (optional): the volume keys option and connecting AirPlay devices.
- **Bluetooth** and **Local Network** (optional): listing nearby Bluetooth headphones and AirPlay receivers.

### Updates

Settings › General › Software Update checks this repository's releases (once a day, or Check Now). To update, download the new zip and replace the app in Applications.

### Uninstall

Quit SoundControl (right-click the menu bar icon › Quit), delete the app, and if you like its settings in `~/.config/soundcontrol/`. If you turned on Start at Login, turn it off first, or delete `~/Library/LaunchAgents/local.dev.soundcontrol.plist`.

## Build from source

```bash
cargo build --release
./scripts/bundle.sh          # builds and signs target/SoundControl.app
open target/SoundControl.app
```

macOS grants the **System Audio Recording** permission to the app bundle, so run the bundle, not `cargo run`, to process Mac audio. `bundle.sh` signs with a local certificate named "SoundControl Dev" if your keychain has one (permissions then survive rebuilds), and ad hoc otherwise.

Tests (silent, headless):

```bash
cargo test --release
```

## Links

| Action | Link |
|---|---|
| Set a row's volume | `soundcontrol://volume?app=Music&value=50` |
| Change it by a step | `soundcontrol://volume?app=Output&change=-10` |
| Mute | `soundcontrol://mute?app=Spotify&state=on` (`off`, or no `state` to toggle) |
| Boost | `soundcontrol://boost?app=Safari&state=on` |
| Output or input device | `soundcontrol://output?device=AirPods` · `soundcontrol://input?device=…` |
| Load a scene | `soundcontrol://scene?name=Work` |

`app` is Output, Input, Sound Effects or an open app's name; devices match their name or nickname. In Shortcuts, use the **Open URLs** action.

## Releases

`./scripts/release.sh` publishes the version in `Cargo.toml` as a GitHub release; Settings › General › Software Update finds it. Builds are not notarized; [Install](#install) explains the first launch.

## License

MIT. See [LICENSE](LICENSE) and [THIRD_PARTY.md](THIRD_PARTY.md) (AutoEq data).
