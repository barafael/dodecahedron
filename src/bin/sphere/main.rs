//! A sphere whose surface is a half-reflecting mirror and radiates light of a
//! different color at every point (see `mirror.rs`). The glow is reflected
//! repeatedly inside the sphere, so the surface's colors appear at many depths.
//!
//! Controls:
//!   - drag with the left mouse button to orbit the camera around the sphere
//!   - scroll to zoom in / out
//!   - the frame rate is shown in the top left corner (Bevy's FPS overlay)
//!   - the panel below it adjusts reflectivity, bounces and the light field
//!
//! Parameters can be set on the command line, e.g.:
//!     cargo run --bin sphere -- --light-speed 0.4 --brightness 2.5

use bevy::{
    asset::AssetMetaCheck,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    picking::{hover::HoverMap, pointer::PointerId},
    post_process::bloom::Bloom,
    prelude::*,
};

mod mirror;
mod ui;

use mirror::{SphereMirrorMaterial, SphereMirrorPlugin, SphereMirrorScene};

/// Closest the camera may get to the origin (the sphere's radius is 1).
const MIN_DISTANCE: f32 = 2.5;
/// Farthest the camera may get from the origin.
const MAX_DISTANCE: f32 = 40.0;

// Live-adjustable parameter ranges. The UI sliders and the command-line parser
// share these so they cannot drift apart.
pub const MAX_BOUNCES: u32 = 64;
pub const MIN_EMISSION_SPEED: f32 = 0.0;
pub const MAX_EMISSION_SPEED: f32 = 2.0;
pub const MIN_EMISSION_SCALE: f32 = 0.2;
pub const MAX_EMISSION_SCALE: f32 = 6.0;
pub const MIN_EMISSION_STRENGTH: f32 = 0.0;
pub const MAX_EMISSION_STRENGTH: f32 = 5.0;
const MIN_ROTATE_SPEED: f32 = 0.0001;
const MAX_ROTATE_SPEED: f32 = 0.1;
const MIN_ZOOM_SPEED: f32 = 0.001;
const MAX_ZOOM_SPEED: f32 = 1.0;

const USAGE: &str = "\
Sphere mirror — drag to rotate, scroll to zoom

Usage: sphere [OPTIONS]

Options:
  --distance <f32>        Initial camera distance (2.5..=40, default 6)
  --rotate-speed <f32>    Radians per pixel of drag (default 0.008)
  --zoom-speed <f32>      Zoom exponent per scroll notch (default 0.1)
  --reflectivity <f32>    Reflected fraction per hit, 0..=1 (default 0.78)
  --bounces <u32>         Maximum traced reflections, 0..=64 (default 32)
  --light-speed <f32>     Color field speed (0..=2, default 0.25)
  --pattern-scale <f32>   Spatial frequency of the colors (0.2..=6, default 1.6)
  --brightness <f32>      Emitted light strength (0..=5, default 1.8)
  -h, --help              Print this help
";

const BACKGROUND: Color = Color::srgb(0.01, 0.01, 0.015);

/// Pixel-based scroll deltas (touchpads) are divided by this to get "notches".
const PIXELS_PER_NOTCH: f32 = 40.0;

/// Tunable parameters for the scene.
#[derive(Resource, Clone, Debug)]
struct Config {
    /// Initial distance from the camera to the origin.
    distance: f32,
    /// Camera rotation per pixel of mouse drag (radians).
    rotate_speed: f32,
    /// Zoom factor per scroll notch: each notch scales the distance by e^(∓zoom_speed).
    zoom_speed: f32,
    /// Fraction of light the surface reflects, 0..=1; the rest passes through.
    reflectivity: f32,
    /// Maximum number of reflections traced inside the sphere.
    bounces: u32,
    /// How fast the color field moves, in turns per second.
    emission_speed: f32,
    /// Spatial frequency of the color field.
    emission_scale: f32,
    /// Linear brightness of the emitted light.
    emission_strength: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            distance: 6.0,
            rotate_speed: 0.008,
            zoom_speed: 0.1,
            reflectivity: 0.78,
            bounces: 32,
            emission_speed: 0.25,
            emission_scale: 1.6,
            emission_strength: 1.8,
        }
    }
}

impl Config {
    /// Read overrides from the command line (`--light-speed <f32>`, etc.).
    fn from_args() -> Self {
        fn value<T: std::str::FromStr>(flag: &str, v: Option<String>) -> T {
            v.and_then(|v| v.parse().ok()).unwrap_or_else(|| {
                eprintln!("{flag} expects a number");
                std::process::exit(2);
            })
        }
        let mut cfg = Self::default();
        let mut args = std::env::args().skip(1);
        while let Some(flag) = args.next() {
            if flag == "--help" || flag == "-h" {
                print!("{USAGE}");
                std::process::exit(0);
            }
            let v = args.next();
            match flag.as_str() {
                "--distance" => cfg.distance = value(&flag, v),
                "--rotate-speed" => cfg.rotate_speed = value(&flag, v),
                "--zoom-speed" => cfg.zoom_speed = value(&flag, v),
                "--reflectivity" => cfg.reflectivity = value(&flag, v),
                "--bounces" => cfg.bounces = value(&flag, v),
                "--light-speed" => cfg.emission_speed = value(&flag, v),
                "--pattern-scale" => cfg.emission_scale = value(&flag, v),
                "--brightness" => cfg.emission_strength = value(&flag, v),
                other => {
                    eprintln!("unknown argument: {other}");
                    std::process::exit(2);
                }
            }
        }
        cfg.sanitize();
        cfg
    }

    /// Clamp every value into a range the scene can render. Non-finite floats
    /// (e.g. `NaN` or `inf`) fall back to their defaults.
    fn sanitize(&mut self) {
        let defaults = Self::default();
        self.distance = clamp_finite(self.distance, MIN_DISTANCE, MAX_DISTANCE, defaults.distance);
        self.rotate_speed = clamp_finite(
            self.rotate_speed,
            MIN_ROTATE_SPEED,
            MAX_ROTATE_SPEED,
            defaults.rotate_speed,
        );
        self.zoom_speed = clamp_finite(
            self.zoom_speed,
            MIN_ZOOM_SPEED,
            MAX_ZOOM_SPEED,
            defaults.zoom_speed,
        );
        self.reflectivity = clamp_finite(self.reflectivity, 0.0, 1.0, defaults.reflectivity);
        self.bounces = self.bounces.min(MAX_BOUNCES);
        self.emission_speed = clamp_finite(
            self.emission_speed,
            MIN_EMISSION_SPEED,
            MAX_EMISSION_SPEED,
            defaults.emission_speed,
        );
        self.emission_scale = clamp_finite(
            self.emission_scale,
            MIN_EMISSION_SCALE,
            MAX_EMISSION_SCALE,
            defaults.emission_scale,
        );
        self.emission_strength = clamp_finite(
            self.emission_strength,
            MIN_EMISSION_STRENGTH,
            MAX_EMISSION_STRENGTH,
            defaults.emission_strength,
        );
    }
}

/// Clamp `value` to `min..=max`, replacing non-finite values with `fallback`.
fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// A camera that sits on a sphere around the origin and always looks at it.
/// Its orientation is the `Transform` rotation; its position is derived from that and `distance`.
#[derive(Component)]
struct OrbitCamera {
    distance: f32,
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Sphere mirror — drag to rotate, scroll to zoom".into(),
                        // On the web, render into the page's canvas and keep it sized to the window.
                        canvas: Some("#bevy".into()),
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                })
                // Static hosts (e.g. GitHub Pages) serve no `.meta` files; do not ask for them.
                .set(AssetPlugin {
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                }),
        )
        .add_plugins((SphereMirrorPlugin, ui::ControlsPlugin))
        .insert_resource(Config::from_args())
        .insert_resource(ClearColor(BACKGROUND))
        .add_systems(Startup, setup)
        .add_systems(Update, (orbit_controls, apply_config))
        .run();
}

fn setup(
    mut commands: Commands,
    cfg: Res<Config>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SphereMirrorMaterial>>,
) {
    commands.spawn((
        // RADIUS in the shader must match this scale.
        Mesh3d(meshes.add(Sphere::new(1.0).mesh().ico(5).unwrap())),
        MeshMaterial3d(materials.add(SphereMirrorMaterial {
            scene: mirror_scene(&cfg),
        })),
    ));

    let distance = cfg.distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
    commands.spawn((
        Camera3d::default(),
        OrbitCamera { distance },
        Transform::from_translation(Vec3::new(3.0, 1.0, 0.0).normalize() * distance)
            .looking_at(Vec3::ZERO, Vec3::Y),
        // The emission is HDR, so a little bloom makes it read as light.
        Bloom {
            intensity: 0.2,
            ..Bloom::NATURAL
        },
    ));
}

/// The uniform the shader reads, built from the current configuration.
fn mirror_scene(cfg: &Config) -> SphereMirrorScene {
    SphereMirrorScene {
        background: Vec4::from_array(BACKGROUND.to_linear().to_f32_array()),
        reflectivity: cfg.reflectivity.clamp(0.0, 1.0),
        emission_speed: cfg.emission_speed,
        emission_scale: cfg.emission_scale,
        emission_strength: cfg.emission_strength,
        max_bounces: cfg.bounces.min(MAX_BOUNCES),
    }
}

/// Carries changes made to [`Config`] (e.g. from the UI) over to the material.
fn apply_config(
    cfg: Res<Config>,
    mirrors: Query<&MeshMaterial3d<SphereMirrorMaterial>>,
    mut materials: ResMut<Assets<SphereMirrorMaterial>>,
) {
    if !cfg.is_changed() {
        return;
    }
    for handle in &mirrors {
        if let Some(mut material) = materials.get_mut(&handle.0) {
            material.scene = mirror_scene(&cfg);
        }
    }
}

/// Whether the mouse pointer is over a UI element.
/// Bevy's picking `HoverMap` already tracks UI nodes, so filtering its hits by
/// `Node` gives the answer without any extra input bookkeeping.
fn pointer_over_ui(hover_map: &HoverMap, ui_nodes: &Query<(), With<Node>>) -> bool {
    hover_map
        .get(&PointerId::Mouse)
        .is_some_and(|hits| hits.keys().any(|&e| ui_nodes.contains(e)))
}

/// Left-drag rotates the camera around the origin, scrolling changes its distance.
/// Drags that start on the UI panel, and scrolling over it, are left to the UI.
/// The sphere itself is never touched.
// Bevy systems take their parameters as arguments; this one legitimately needs all eight.
#[allow(clippy::too_many_arguments)]
fn orbit_controls(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    hover_map: Res<HoverMap>,
    ui_nodes: Query<(), With<Node>>,
    cfg: Res<Config>,
    mut cams: Query<(&mut Transform, &mut OrbitCamera)>,
    mut dragging: Local<bool>,
) {
    let over_ui = pointer_over_ui(&hover_map, &ui_nodes);
    if buttons.just_pressed(MouseButton::Left) {
        *dragging = !over_ui;
    }
    if !buttons.pressed(MouseButton::Left) {
        *dragging = false;
    }
    let drag = if *dragging { motion.delta } else { Vec2::ZERO };
    let notches = if over_ui {
        0.0
    } else {
        match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_NOTCH,
        }
    };

    for (mut transform, mut orbit) in &mut cams {
        if drag != Vec2::ZERO {
            // Rotate about the camera's own up and right axes rather than the world's,
            // so there are no poles and the sphere can be viewed from any angle.
            let yaw = Quat::from_rotation_y(-drag.x * cfg.rotate_speed);
            let pitch = Quat::from_rotation_x(-drag.y * cfg.rotate_speed);
            transform.rotation = (transform.rotation * yaw * pitch).normalize();
        }
        if notches != 0.0 {
            orbit.distance = (orbit.distance * (-notches * cfg.zoom_speed).exp())
                .clamp(MIN_DISTANCE, MAX_DISTANCE);
        }
        // The camera looks down its local -Z, so placing it on its local +Z keeps it aimed at the origin.
        transform.translation = transform.rotation * Vec3::Z * orbit.distance;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out_of_range_config() -> Config {
        Config {
            distance: 1.0,
            rotate_speed: -1.0,
            zoom_speed: 100.0,
            reflectivity: 2.0,
            bounces: 999,
            emission_speed: 100.0,
            emission_scale: 0.0,
            emission_strength: -3.0,
        }
    }

    #[test]
    fn sanitize_clamps_values_into_range() {
        let mut cfg = out_of_range_config();
        cfg.sanitize();

        assert_eq!(cfg.distance, MIN_DISTANCE);
        assert_eq!(cfg.rotate_speed, MIN_ROTATE_SPEED);
        assert_eq!(cfg.zoom_speed, MAX_ZOOM_SPEED);
        assert_eq!(cfg.reflectivity, 1.0);
        assert_eq!(cfg.bounces, MAX_BOUNCES);
        assert_eq!(cfg.emission_speed, MAX_EMISSION_SPEED);
        assert_eq!(cfg.emission_scale, MIN_EMISSION_SCALE);
        assert_eq!(cfg.emission_strength, MIN_EMISSION_STRENGTH);
    }

    #[test]
    fn sanitize_replaces_non_finite_values_with_defaults() {
        let defaults = Config::default();
        let mut cfg = Config {
            distance: f32::NEG_INFINITY,
            rotate_speed: f32::NAN,
            zoom_speed: f32::INFINITY,
            reflectivity: f32::NAN,
            bounces: 0,
            emission_speed: f32::NAN,
            emission_scale: f32::INFINITY,
            emission_strength: f32::NEG_INFINITY,
        };
        cfg.sanitize();

        assert_eq!(cfg.distance, defaults.distance);
        assert_eq!(cfg.rotate_speed, defaults.rotate_speed);
        assert_eq!(cfg.zoom_speed, defaults.zoom_speed);
        assert_eq!(cfg.reflectivity, defaults.reflectivity);
        assert_eq!(cfg.bounces, 0);
        assert_eq!(cfg.emission_speed, defaults.emission_speed);
        assert_eq!(cfg.emission_scale, defaults.emission_scale);
        assert_eq!(cfg.emission_strength, defaults.emission_strength);
    }
}
