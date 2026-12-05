# Sphere mirror

A sphere variant of the dodecahedron infinity-mirror demo. The sphere's surface
is a half-reflecting mirror, and every point of it radiates light of its own
color. A custom WESL fragment shader traces camera rays into the sphere
analytically: at each inner-surface hit it accumulates that point's emission and
reflects a fraction of the light back inside. The glowing surface therefore
appears repeatedly at different depths.

The color field is a smooth, time-varying HSV pattern on the sphere, so every
point has a different hue and the whole surface flows over time.

## Running

Requires a stable Rust toolchain and a GPU/driver that supports WESL shaders
(Bevy 0.20 / wgpu).

```sh
cargo run --release
```

Debug builds optimize dependencies but leave this crate at `opt-level = 1`.
The shader is expensive, so use `--release` for a representative frame rate.

## Controls

- **Left-drag** — orbit the camera around the sphere.
- **Scroll** — zoom in and out.
- **Panel** (top left, below Bevy's FPS overlay) — adjust reflectivity, maximum
  bounces, light speed, pattern scale, and brightness while the app runs.

## Command-line parameters

Every panel parameter can also be set at startup. Values are clamped to the
same ranges as the sliders; non-finite floats fall back to their defaults.

```text
--distance <f32>        Initial camera distance (2.5..=40, default 6)
--rotate-speed <f32>    Radians per pixel of drag (default 0.008)
--zoom-speed <f32>      Zoom exponent per scroll notch (default 0.1)
--reflectivity <f32>    Reflected fraction per hit, 0..=1 (default 0.78)
--bounces <u32>         Maximum traced reflections, 0..=64 (default 32)
--light-speed <f32>     Color field speed (0..=2, default 0.25)
--pattern-scale <f32>   Spatial frequency of the colors (0.2..=6, default 1.6)
--brightness <f32>      Emitted light strength (0..=5, default 1.8)
-h, --help              Print usage
```

For example:

```sh
cargo run --release -- --light-speed 0.4 --pattern-scale 2.2 --brightness 2.5
```

## Layout

| File | Purpose |
| --- | --- |
| `src/main.rs` | App setup, configuration, camera, CLI parsing |
| `src/mirror.rs` | Sphere mirror material and uniform |
| `src/ui.rs` | Feathers panel and FPS overlay |
| `assets/shaders/sphere_mirror.wesl` | Ray-traced emissive half-mirror |

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo check --all-targets
```

Configuration tests cover range clamping and non-finite input.
