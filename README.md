# SoundControl

A menu bar audio control app for macOS, written in Rust ([egui](https://github.com/emilk/egui)).

- Volume, mute and output device for every app that plays sound
- Effects on the whole Mac or on one app: 10-band EQ (23 presets), headphone EQ (AutoEq profiles), balance, Volume Overdrive up to 400 %, Magic Boost, and any installed Audio Unit effect (with its own window when it has one)
- Send an app to another output, or play through several outputs at once (output groups)
- Quick Configs, favorites, Timed Mute, per-device nicknames, max volume and preferred device order
- Bluetooth and AirPlay devices from the menu, Super Volume Keys, mic mute indicator
- `soundcontrol://` links for the Shortcuts app, Terminal, Raycast or Alfred

With no effect on, the Mac's audio plays untouched: SoundControl only processes it while something needs it.

## Requirements

macOS 14.2 or later (Core Audio process taps).

## Build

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
| Magic Boost | `soundcontrol://boost?app=Safari&state=on` |
| Output or input device | `soundcontrol://output?device=AirPods` · `soundcontrol://input?device=…` |
| Load a Quick Config | `soundcontrol://quickconfig?name=Work` |

`app` is Output, Input, Sound Effects or an open app's name; devices match their name or nickname. In Shortcuts, use the **Open URLs** action.

## Releases

`./scripts/release.sh` publishes the version in `Cargo.toml` as a GitHub release; Settings › General › Software Update finds it. Builds are not notarized: on another Mac, Control-click the app and choose Open the first time.

## License

MIT. See [LICENSE](LICENSE) and [THIRD_PARTY.md](THIRD_PARTY.md) (AutoEq data).
