# Dodecahedron

A Bevy demo of a wireframe dodecahedron whose faces are inward-facing half
mirrors. A custom WESL fragment shader traces rays inside the solid, so the
nodes, edges, LEDs and lamps appear reflected repeatedly — an exact "infinity
mirror" for a shape a real one cannot be built in.

The dodecahedron's geometry (20 vertices, 30 edges, 12 faces) is derived at
startup rather than hard-coded. The same descriptions are uploaded to the
shader, where all intersections are computed analytically. The LEDs animate
through a rainbow that flows along the edges and spirals around the solid.

## Running

Requires a stable Rust toolchain and a GPU/driver that supports WESL shaders
(Bevy 0.20 / wgpu).

```sh
cargo run --release
```

Debug builds optimize dependencies but leave this crate at `opt-level = 1`.
The shader is expensive, so use `--release` for a representative frame rate.

## Controls

- **Left-drag** — orbit the camera around the dodecahedron.
- **Scroll** — zoom in and out.
- **Panel** (top left, below Bevy's FPS overlay) — adjust reflectivity, maximum
  bounces, edge thickness, and node radius while the app runs.

## Command-line parameters

Every panel parameter can also be set at startup. Values are clamped to the
same ranges as the sliders; non-finite floats fall back to their defaults.

```text
--edge-thickness <f32>  Edge cylinder diameter (0.005..=0.2, default 0.05)
--node-radius <f32>     Node sphere radius (0.02..=0.3, default 0.1)
--distance <f32>        Initial camera distance (2.5..=40, default 6)
--rotate-speed <f32>    Radians per pixel of drag (default 0.008)
--zoom-speed <f32>      Zoom exponent per scroll notch (default 0.1)
--reflectivity <f32>    Reflected fraction per face, 0..=1 (default 0.7)
--bounces <u32>         Maximum traced reflections, 0..=64 (default 32)
-h, --help              Print usage
```

For example:

```sh
cargo run --release -- --edge-thickness 0.08 --reflectivity 0.85 --bounces 48
```

## Layout

| File | Purpose |
| --- | --- |
| `src/main.rs` | App setup, configuration, camera, CLI parsing |
| `src/geometry.rs` | Dodecahedron vertices, edges, faces, face mesh |
| `src/mirror.rs` | Mirror material, lamp handling, scene uniform upload |
| `src/leds.rs` | The 420 LED colors and their rainbow animation |
| `src/ui.rs` | Feathers panel and FPS overlay |
| `assets/shaders/half_mirror.wesl` | Ray-traced mirror shader |

## Checks

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo check --all-targets
```

Geometry tests cover topology, edge length, face planes, and the generated face
mesh. Configuration tests cover range clamping and non-finite input.
