# SoundControl

A volume control for every app on your Mac, in the menu bar. Written in Rust ([egui](https://github.com/emilk/egui)), with no audio driver to install.

![The full view with the 10-band equalizer open on the Output row](docs/eq.png)

- Volume, mute and output device for every app that plays sound
- Effects on the whole Mac or on one app: 10-band EQ (12 presets, from Clear Voices to Late Night), headphone EQ (AutoEq profiles), balance, Volume Overdrive up to 400 %, Boost, and any installed Audio Unit effect (with its own window when it has one)
- Send an app to another output, or play through several outputs at once (output groups)
- Scenes (saved setups), favorite apps, Timed Mute, per-device nicknames, max volume and preferred device order
- Bluetooth and AirPlay devices from the menu, volume keys that control SoundControl, mic mute indicator
- `soundcontrol://` links for the Shortcuts app, Terminal, Raycast or Alfred

With no effect on, the Mac's audio plays untouched: SoundControl only processes it while something needs it.

| Compact, dark | Compact, light |
|---|---|
| ![Compact panel, dark theme](docs/panel-dark.png) | ![Compact panel, light theme](docs/panel-light.png) |

## How it works

- **No driver.** Per-app audio comes from Core Audio process taps (macOS 14.2+). Quit the app and the Mac plays directly again.
- **Real-time safe.** Each app's audio runs through its own effect chain in the audio callback, which never waits for the interface. Everything leaves through a guard that fades in and out, clamps to full scale and turns bad samples into silence.
- **Never silent while macOS asks.** Taps start unmuted and take over only once audio is flowing, so an open permission dialog can't leave the Mac without sound.
- **Tested headless.** The tests measure the DSP (EQ gain at the band center, limiter release, Boost latency) and check that every control has a name for VoiceOver.

It is a young, one-person project. Per-app effects, Bluetooth and AirPlay connections and plugin windows have had little testing on other Macs: [issues](https://github.com/JavierAnd0/SoundControl/issues) are welcome.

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
