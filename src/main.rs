//! A static wireframe dodecahedron (gray nodes, black edges) centered at the origin.
//!
//! Controls:
//!   - drag with the left mouse button to orbit the camera around the dodecahedron
//!   - scroll to zoom in / out
//!
//! Parameters can be set on the command line, e.g.:
//!     cargo run -- --edge-thickness 0.08

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;

/// Closest the camera may get to the origin (the dodecahedron's circumradius is √3 ≈ 1.73).
const MIN_DISTANCE: f32 = 2.5;
/// Farthest the camera may get from the origin.
const MAX_DISTANCE: f32 = 40.0;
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
}

impl Default for Config {
    fn default() -> Self {
        Self {
            edge_thickness: 0.05,
            node_radius: 0.1,
            distance: 6.0,
            rotate_speed: 0.008,
            zoom_speed: 0.1,
        }
    }
}

impl Config {
    /// Read overrides from the command line (`--edge-thickness <f32>`, etc.).
    fn from_args() -> Self {
        let mut cfg = Self::default();
        let mut args = std::env::args().skip(1);
        while let Some(flag) = args.next() {
            let target = match flag.as_str() {
                "--edge-thickness" => &mut cfg.edge_thickness,
                "--node-radius" => &mut cfg.node_radius,
                "--distance" => &mut cfg.distance,
                "--rotate-speed" => &mut cfg.rotate_speed,
                "--zoom-speed" => &mut cfg.zoom_speed,
                other => {
                    eprintln!("unknown argument: {other}");
                    std::process::exit(2);
                }
            };
            match args.next().and_then(|v| v.parse().ok()) {
                Some(v) => *target = v,
                None => {
                    eprintln!("{flag} expects a number");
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

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Dodecahedron — drag to rotate, scroll to zoom".into(),
                ..default()
            }),
            ..default()
        }))
        .insert_resource(Config::from_args())
        .insert_resource(ClearColor(Color::srgb(0.95, 0.95, 0.95)))
        .insert_resource(GlobalAmbientLight {
            brightness: 400.0,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(Update, orbit_controls)
        .run();
}

/// The 20 vertices of a regular dodecahedron centered at the origin
/// (circumradius √3, edge length 2/φ).
fn dodecahedron_vertices() -> Vec<Vec3> {
    let phi = (1.0 + 5.0_f32.sqrt()) / 2.0;
    let inv = 1.0 / phi;
    let mut v = Vec::with_capacity(20);
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                v.push(Vec3::new(x, y, z));
            }
        }
    }
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            v.push(Vec3::new(0.0, a * inv, b * phi));
            v.push(Vec3::new(a * inv, b * phi, 0.0));
            v.push(Vec3::new(a * phi, 0.0, b * inv));
        }
    }
    v
}

/// The 30 edges: every pair of vertices at exactly edge length apart.
fn dodecahedron_edges(verts: &[Vec3]) -> Vec<(usize, usize)> {
    let edge_len = 2.0 / ((1.0 + 5.0_f32.sqrt()) / 2.0);
    let mut edges = Vec::new();
    for i in 0..verts.len() {
        for j in (i + 1)..verts.len() {
            if (verts[i].distance(verts[j]) - edge_len).abs() < 1e-3 {
                edges.push((i, j));
            }
        }
    }
    debug_assert_eq!(edges.len(), 30);
    edges
}

fn setup(
    mut commands: Commands,
    cfg: Res<Config>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let verts = dodecahedron_vertices();
    let edges = dodecahedron_edges(&verts);

    let node_mesh = meshes.add(Sphere::new(cfg.node_radius).mesh().ico(3).unwrap());
    let node_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.55, 0.55),
        perceptual_roughness: 0.6,
        ..default()
    });
    let edge_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        perceptual_roughness: 0.8,
        ..default()
    });

    // Nodes
    for &p in &verts {
        commands.spawn((
            Mesh3d(node_mesh.clone()),
            MeshMaterial3d(node_mat.clone()),
            Transform::from_translation(p),
        ));
    }

    // Edges: a unit-height cylinder along +Y, scaled to length and rotated onto the edge.
    let edge_mesh = meshes.add(Cylinder::new(cfg.edge_thickness / 2.0, 1.0));
    for (i, j) in edges {
        let (a, b) = (verts[i], verts[j]);
        let dir = b - a;
        commands.spawn((
            Mesh3d(edge_mesh.clone()),
            MeshMaterial3d(edge_mat.clone()),
            Transform {
                translation: (a + b) / 2.0,
                rotation: Quat::from_rotation_arc(Vec3::Y, dir.normalize()),
                scale: Vec3::new(1.0, dir.length(), 1.0),
            },
        ));
    }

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

/// Left-drag rotates the camera around the origin, scrolling changes its distance.
/// The dodecahedron itself is never touched.
fn orbit_controls(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    cfg: Res<Config>,
    mut cams: Query<(&mut Transform, &mut OrbitCamera)>,
) {
    let drag = if buttons.pressed(MouseButton::Left) {
        motion.delta
    } else {
        Vec2::ZERO
    };
    let notches = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_NOTCH,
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
