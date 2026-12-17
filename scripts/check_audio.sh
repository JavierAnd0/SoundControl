#!/bin/zsh
# Checks that the Mac's audio reaches the speakers through SoundControl, without playing any sound.
# Reads the status the running app writes each second (~/.config/soundcontrol/status.json).
# For the signal check, something must already be playing (Music, a video...).
# Exit 0: audio OK; 1: a problem (printed); 2: can't tell (nothing playing).
set -u
cd "$(dirname "$0")/.."
st=~/.config/soundcontrol/status.json
fail() { print -r -- "FAIL: $1"; exit 1; }

vol=$(osascript -e 'output volume of (get volume settings)')
muted=$(osascript -e 'output muted of (get volume settings)')
[[ $muted == true ]] && fail "macOS output is muted"
(( vol == 0 )) && fail "macOS output volume is 0"

pids=(${(f)"$(pgrep -x soundcontrol)"})
(( ${#pids} == 0 )) && { print "OK: SoundControl isn't running, so audio plays directly (volume $vol%)."; exit 0; }
(( ${#pids} > 1 )) && fail "${#pids} copies of SoundControl are running: ${pids[*]}"
bundle=target/SoundControl.app/Contents/MacOS/soundcontrol
running=$(ps -o lstart= -p $pids[1] | xargs)
if [[ -f $bundle ]] && (( $(stat -f %m $bundle) > $(date -j -f "%a %b %d %T %Y" "$running" +%s) )); then
  fail "the running SoundControl (pid $pids[1]) is older than the last bundle: restart it"
fi

[[ -f $st ]] || fail "no status file: is this build older than the status writer?"
# A freshly opened app writes its first status within ~25 s.
for i in {1..30}; do
  grep -q "\"pid\":$pids[1]," $st && break
  sleep 1
done
python3 -I - "$st" "$pids[1]" <<'PY'
import json, sys, time
s = json.load(open(sys.argv[1])); pid = int(sys.argv[2])
if s["pid"] != pid: sys.exit(print(f"FAIL: status is from pid {s['pid']}, running is {pid}") or 1)
age = time.time() - s["at"]
if s["tap_on"] and age > 5: sys.exit(print(f"FAIL: tap is on but status is {age:.0f} s old (app stuck?)") or 1)
if s["other_router"]: print(f"NOTE: {s['other_router']} is running, so SoundControl's tap waits; audio goes through it.")
if s["output_muted"]: sys.exit(print("FAIL: Output row is muted in SoundControl") or 1)
if s.get("tap_starting_secs") is not None:
    print(f"OK (audio plays directly): SoundControl's tap has been starting for {s['tap_starting_secs']} s; macOS is likely waiting for the System Audio Recording dialog."); sys.exit(0)
if not s["tap_on"]:
    print("OK: tap off, audio plays directly." + ("" if not s["needs_processing"] else " (effects are on but paused)")); sys.exit(0)
if not s["playing_apps"]: print("UNKNOWN: tap on, but nothing is playing, so the signal can't be checked."); sys.exit(2)
if s["peak_in"] <= 0: sys.exit(print(f"FAIL: {', '.join(s['playing_apps'])} playing, but no audio reaches the tap") or 1)
if s["peak_out"] <= 0: sys.exit(print(f"FAIL: audio reaches the tap (peak {s['peak_in']:.2f}) but nothing leaves it") or 1)
print(f"OK: through the tap, in {s['peak_in']:.2f} → out {s['peak_out']:.2f} ({', '.join(s['playing_apps'])})")
PY
