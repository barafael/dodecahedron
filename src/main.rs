//! A static wireframe dodecahedron (gray nodes, black edges) centered at the origin,
//! with a camera orbiting around it.
//!
//! Edge thickness can be set on the command line:
//!     cargo run -- --edge-thickness 0.08

use bevy::prelude::*;

/// Tunable parameters for the scene.
#[derive(Resource, Clone, Debug)]
struct Config {
    /// Diameter of the edge cylinders (world units).
    edge_thickness: f32,
    /// Radius of the node spheres (world units).
    node_radius: f32,
    /// Distance from the camera to the origin.
    orbit_radius: f32,
    /// Height of the camera above the XZ plane.
    orbit_height: f32,
    /// Orbit speed in radians per second.
    orbit_speed: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            edge_thickness: 0.05,
            node_radius: 0.1,
            orbit_radius: 6.0,
            orbit_height: 2.0,
            orbit_speed: 0.5,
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
                "--orbit-radius" => &mut cfg.orbit_radius,
                "--orbit-height" => &mut cfg.orbit_height,
                "--orbit-speed" => &mut cfg.orbit_speed,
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

#[derive(Component)]
struct OrbitCamera;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(Config::from_args())
        .insert_resource(ClearColor(Color::srgb(0.95, 0.95, 0.95)))
        .insert_resource(GlobalAmbientLight {
            brightness: 400.0,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(Update, orbit_camera)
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

    commands.spawn((
        DirectionalLight {
            illuminance: 8_000.0,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn((
        Camera3d::default(),
        OrbitCamera,
        Transform::from_xyz(cfg.orbit_radius, cfg.orbit_height, 0.0)
            .looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Moves the camera on a circle around the Y axis, always looking at the origin.
/// The dodecahedron itself is never touched.
fn orbit_camera(
    time: Res<Time>,
    cfg: Res<Config>,
    mut cams: Query<&mut Transform, With<OrbitCamera>>,
) {
    let angle = time.elapsed_secs() * cfg.orbit_speed;
    for mut t in &mut cams {
        *t = Transform::from_xyz(
            cfg.orbit_radius * angle.cos(),
            cfg.orbit_height,
            cfg.orbit_radius * angle.sin(),
        )
        .looking_at(Vec3::ZERO, Vec3::Y);
    }
}
