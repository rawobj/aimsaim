# AimsAim

A 3D aim trainer written in Rust with [Bevy](https://bevy.org).

It has drills for flicks, precision, timing, peeks, counter-strafing, spray control and long-range
taps. Every run ends with a rating and a rank, so you can see whether you are getting better.
You can paste in a Valorant crosshair code to train with the same crosshair you play with.

## Drills

| Drill | What it trains |
|---|---|
| Headshot Gridshot | Flicks between head-sized targets in an eye-level band. |
| Precision Gridshot | Gridshot with tiny targets. Stop dead before every click. |
| Micro-Correction | A head appears just off your crosshair. Adjust a hair and tap. |
| Step Flicks | One head at a time, 5–15° from the last. Short flicks that stop on the head. |
| Timed Shots | Kill each head before it shrinks away. Kills shorten the time, misses give some back. |
| Wide-Swing & Jiggle | Bots peek a corner with jiggles or wide swings. Pre-aim the edge. |
| Counter-Strafe Duel | Strafe with A/D, counter-strafe when a bot appears, then tap. Moving shots bloom. |
| Burst Reset | Rifle recoil. Burst, let it reset, burst again. |
| Long Range Taps | Heads 40–65 m away, about the size of a crosshair dot. |

The drills are plain RON files in `assets/drills/`, loaded at startup, so you can tweak them or add
your own.

## Running

Needs Rust 1.85 or newer.

```sh
cargo run --release
```

On Linux, Bevy needs the ALSA and udev headers: `alsa-lib` and `systemd-libs` on Arch,
`libasound2-dev` and `libudev-dev` on Debian and Ubuntu.
