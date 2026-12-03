//! A static wireframe dodecahedron (gray nodes, black edges) centered at the origin,
//! whose faces are inward-facing half-reflective mirrors (see `mirror.rs`).
//!
//! Controls:
//!   - drag with the left mouse button to orbit the camera around the dodecahedron
//!   - scroll to zoom in / out
//!   - the frame rate is shown in the top left corner (Bevy's FPS overlay)
//!   - the panel below it adjusts reflectivity, bounces, edge thickness and node radius
//!
//! Parameters can be set on the command line, e.g.:
//!     cargo run -- --edge-thickness 0.08

use bevy::{
    dev_tools::fps_overlay::FpsOverlayPlugin,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
};

mod geometry;
mod mirror;
mod ui;

use geometry::Dodecahedron;
use mirror::{HalfMirrorMaterial, MirrorPlugin, MirrorSettings};

/// Closest the camera may get to the origin (the dodecahedron's circumradius is √3 ≈ 1.73).
const MIN_DISTANCE: f32 = 2.5;
/// Farthest the camera may get from the origin.
const MAX_DISTANCE: f32 = 40.0;
const BACKGROUND: Color = Color::srgb(0.02, 0.02, 0.025);
const NODE_COLOR: Color = Color::srgb(0.55, 0.55, 0.55);
const EDGE_COLOR: Color = Color::BLACK;

/// Pixel-based scroll deltas (touchpads) are divided by this to get "notches".
const PIXELS_PER_NOTCH: f32 = 40.0;

/// Tunable parameters for the scene.
#[derive(Resource, Clone, Debug)]
struct Config {
    /// Diameter of the edge cylinders (world units).
    edge_thickness: f32,
    /// Radius of the node spheres (world units).
    node_radius: f32,
    /// Initial distance from the camera to the origin.
    distance: f32,
    /// Camera rotation per pixel of mouse drag (radians).
    rotate_speed: f32,
    /// Zoom factor per scroll notch: each notch scales the distance by e^(∓zoom_speed).
    zoom_speed: f32,
    /// Fraction of light the faces reflect back inwards, 0..=1; the rest passes through.
    reflectivity: f32,
    /// Maximum number of reflections traced inside the dodecahedron.
    bounces: u32,
}

// TODO: use better_default crate
impl Default for Config {
    fn default() -> Self {
        Self {
            edge_thickness: 0.05,
            node_radius: 0.1,
            distance: 6.0,
            rotate_speed: 0.008,
            zoom_speed: 0.1,
            reflectivity: 0.7,
            bounces: 32,
        }
    }
}

impl Config {
    /// Read overrides from the command line (`--edge-thickness <f32>`, etc.).
    // TODO: whew, definitely use clap here. Gazooks.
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
            let v = args.next();
            match flag.as_str() {
                "--edge-thickness" => cfg.edge_thickness = value(&flag, v),
                "--node-radius" => cfg.node_radius = value(&flag, v),
                "--distance" => cfg.distance = value(&flag, v),
                "--rotate-speed" => cfg.rotate_speed = value(&flag, v),
                "--zoom-speed" => cfg.zoom_speed = value(&flag, v),
                "--reflectivity" => cfg.reflectivity = value(&flag, v),
                "--bounces" => cfg.bounces = value(&flag, v),
                other => {
                    eprintln!("unknown argument: {other}");
                    std::process::exit(2);
                }
            }
        }
        cfg
    }
}

/// A camera that sits on a sphere around the origin and always looks at it.
/// Its orientation is the `Transform` rotation; its position is derived from that and `distance`.
#[derive(Component)]
struct OrbitCamera {
    distance: f32,
}

/// Marks the node spheres (unit radius, scaled by `Config::node_radius`).
#[derive(Component)]
struct DodecaNode;

/// Marks the edge cylinders (unit diameter and length, scaled to the edge).
#[derive(Component)]
struct DodecaEdge;

// TODO: add a fine coordinate system grid on the ground plane.
fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Dodecahedron — drag to rotate, scroll to zoom".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            MirrorPlugin,
            ui::ControlsPlugin,
            FpsOverlayPlugin::default(),
        ))
        .insert_resource(Config::from_args())
        .insert_resource(ClearColor(BACKGROUND))
        .insert_resource(GlobalAmbientLight {
            brightness: 400.0,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(Update, (orbit_controls, apply_config))
        .run();
}

fn setup(
    mut commands: Commands,
    cfg: Res<Config>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mirror_materials: ResMut<Assets<HalfMirrorMaterial>>,
) {
    let dodeca = Dodecahedron::new();
    let verts = &dodeca.vertices;

    let node_mesh = meshes.add(Sphere::new(1.0).mesh().ico(3).unwrap());
    let node_mat = materials.add(StandardMaterial {
        base_color: NODE_COLOR,
        perceptual_roughness: 0.6,
        ..default()
    });
    let edge_mat = materials.add(StandardMaterial {
        base_color: EDGE_COLOR,
        perceptual_roughness: 0.8,
        ..default()
    });

    // Nodes
    for &p in verts {
        commands.spawn((
            Mesh3d(node_mesh.clone()),
            MeshMaterial3d(node_mat.clone()),
            Transform::from_translation(p).with_scale(Vec3::splat(cfg.node_radius)),
            DodecaNode,
        ));
    }

    // Edges: a unit cylinder along +Y, scaled to thickness and length and rotated onto the edge.
    let edge_mesh = meshes.add(Cylinder::new(0.5, 1.0));
    for &(i, j) in &dodeca.edges {
        let (a, b) = (verts[i], verts[j]);
        let dir = b - a;
        commands.spawn((
            Mesh3d(edge_mesh.clone()),
            MeshMaterial3d(edge_mat.clone()),
            Transform {
                translation: (a + b) / 2.0,
                rotation: Quat::from_rotation_arc(Vec3::Y, dir.normalize()),
                scale: Vec3::new(cfg.edge_thickness, dir.length(), cfg.edge_thickness),
            },
            DodecaEdge,
        ));
    }

    // Faces: inward-facing half-mirrors, ray-traced in the shader.
    commands.spawn((
        Mesh3d(meshes.add(dodeca.face_mesh())),
        MeshMaterial3d(mirror_materials.add(HalfMirrorMaterial::new(
            &dodeca,
            &MirrorSettings {
                reflectivity: cfg.reflectivity,
                max_bounces: cfg.bounces,
                edge_radius: cfg.edge_thickness / 2.0,
                node_radius: cfg.node_radius,
                node_color: NODE_COLOR,
                edge_color: EDGE_COLOR,
                background: BACKGROUND,
            },
        ))),
    ));

    let distance = cfg.distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
    commands
        .spawn((
            Camera3d::default(),
            OrbitCamera { distance },
            Transform::from_translation(Vec3::new(3.0, 1.0, 0.0).normalize() * distance)
                .looking_at(Vec3::ZERO, Vec3::Y),
        ))
        // The light is attached to the camera (shining from its upper right), so the
        // dodecahedron is lit the same way whichever side you look at it from.
        .with_child((
            DirectionalLight {
                illuminance: 8_000.0,
                ..default()
            },
            Transform::default().looking_to(Vec3::new(-0.4, -0.6, -1.0), Vec3::Y),
        ));
}

/// Carries changes made to [`Config`] (e.g. from the UI) over to the scene.
fn apply_config(
    cfg: Res<Config>,
    mut nodes: Query<&mut Transform, (With<DodecaNode>, Without<DodecaEdge>)>,
    mut edges: Query<&mut Transform, (With<DodecaEdge>, Without<DodecaNode>)>,
    mirrors: Query<&MeshMaterial3d<HalfMirrorMaterial>>,
    mut mirror_materials: ResMut<Assets<HalfMirrorMaterial>>,
) {
    if !cfg.is_changed() || cfg.is_added() {
        return;
    }
    for mut t in &mut nodes {
        t.scale = Vec3::splat(cfg.node_radius);
    }
    for mut t in &mut edges {
        t.scale.x = cfg.edge_thickness;
        t.scale.z = cfg.edge_thickness;
    }
    for handle in &mirrors {
        if let Some(mut material) = mirror_materials.get_mut(&handle.0) {
            let scene = &mut material.scene;
            scene.reflectivity = cfg.reflectivity.clamp(0.0, 1.0);
            scene.max_bounces = cfg.bounces;
            scene.edge_radius = cfg.edge_thickness / 2.0;
            scene.node_radius = cfg.node_radius;
        }
    }
}

/// Whether the mouse pointer is over a UI element.
// TODO: This seems too manual. Bevy-picking, or skip entirely? Or is this necessary?
fn pointer_over_ui(hover_map: &HoverMap, ui_nodes: &Query<(), With<Node>>) -> bool {
    hover_map
        .get(&PointerId::Mouse)
        .is_some_and(|hits| hits.keys().any(|&e| ui_nodes.contains(e)))
}

/// Left-drag rotates the camera around the origin, scrolling changes its distance.
/// Drags that start on the UI panel, and scrolling over it, are left to the UI.
/// The dodecahedron itself is never touched.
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
            // so there are no poles and the dodecahedron can be viewed from any angle.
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
