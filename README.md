# ascii-shiba-tui

Rust terminal port of [ascii-shibainu](https://github.com/shibadogcap/ascii-shibainu):
the Tokyo sky and the SDF shiba, drawn into a truecolor cell grid with diff
updates at 30fps.

```bash
cargo build --release
cp target/release/ascii-shiba ~/.local/bin/   # once
ascii-shiba
```

Click the ground to throw the ball, click the dog to pet it, move the mouse and
the dog watches. `q` or `Esc` quits. The grid always matches the terminal size
and follows resizes.

## Flags

| flag | meaning |
| --- | --- |
| `--still` | render one frame and exit |
| `--plain` | with `--still`, print characters without ANSI colors |
| `--size=120x40` | explicit grid size |
| `--theme=night\|sunset\|day\|morning` | pin the palette |
| `--time=16:40` | pin the local clock |
| `--weather=auto\|clear\|cloudy\|rain\|snow` | live Open-Meteo weather or a fixed sky |
| `--weather-report` | fetch the current hourly weather and print it |
| `--coat=aka\|kuro\|shiro\|goma` | coat colour |
| `--seed=N` | engine rng seed (actor time, blink and behaviour timers) |
| `--lat= --lon= --tz=` | another location's sun, moon and weather |
| `--dog` | hide the sky (useful for inspecting the model) |
| `--behavior=stand\|sit\|nap\|sniff` | pin a pose in `--still` |
| `--toss=x,z --sim=3` | throw a ball and simulate seconds in `--still` |

Keys: `q`/`Esc` quit, `t` theme, `w` refresh weather, `v` call a visitor.

## Ported

- Sky: stars, wash, clouds, hills, grass, sun and moon.
- Astronomy: solar/lunar position, lunar phase and Japanese phase names.
- Weather: current and 24-hour hourly Open-Meteo data, rain drops and ripples,
  snow flakes with settled patches that hold and melt.
- Dog: SDF body, pose rig, planted foot-anchor gait, breathing, blinking, tail
  curl and wag, sit/nap/sniff/stretch.
- Shading: the engine's six-vector contour matcher, calibrated from the
  TypeScript build, and the sun/moon-driven lighting.
- Interaction: click to throw and fetch (alert, chase, pickup, return, present),
  petting, pointer gaze.
- Visitor shiba with enter/play/leave, hero chasing and overlap resolution.
- Four coats across all four time-of-day palettes.

## Fidelity

At 124×29, night, napping, the terminal render matches the TypeScript engine's
`toAsciiText()` cell for cell (3596/3596), with the same seed-derived actor
state. `src/matcher.rs` holds the contour vectors measured from the TypeScript
build.

The terminal cell is not square, so the comparison harness sets the engine's
canvas metrics (`ASCII_SHIBA_CELLW`, `CELLH`, `CSSW`, `CSSH`, `OFFX`, `OFFY`);
normal runs use the terminal's own cells.

## Platforms

crossterm covers Linux, macOS, Windows and BSD. Weather uses the system `curl`
(standard on Windows 10+, macOS and Linux) and falls back to clear skies when it
is missing. A Windows build can be cross-compiled with
`cargo build --release --target x86_64-pc-windows-gnu`.

## License

MIT
