//! Inward-facing half-reflective mirrors on the dodecahedron's faces.
//!
//! The faces are drawn with [`HalfMirrorMaterial`], whose fragment shader
//! (`assets/shaders/half_mirror.wesl`) ray-traces the inside of the dodecahedron:
//! a ray from the camera enters through a face, and at every face it meets from
//! the inside, a fraction `reflectivity` is reflected back in and the rest leaves.
//! Nodes, edges, the edge [`Leds`] and [`Lamp`]s are described to the shader
//! analytically, so their repeated reflections ("infinity mirror") come out exact.
//!
//! The faces do not reflect on their outer side.

use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::transform::TransformSystems;

use crate::geometry::Dodecahedron;
use crate::leds::{LED_COUNT, Leds};

/// The most lamps the mirror shader knows about. Must match `MAX_LAMPS` in the shader.
pub const MAX_LAMPS: usize = 16;

/// Converts a lamp's luminous power (lumens, as used by [`PointLight`]) into the
/// shader's display-linear units. Matches Bevy's default camera exposure
/// (EV100 9.7 ≈ ÷1000) and a point light's diffuse falloff (÷4π²).
const LUMENS_TO_SHADER: f32 = 1.0 / (4.0 * std::f32::consts::PI * std::f32::consts::PI * 1000.0);

/// A small glowing lamp at the entity's position. It lights the real scene
/// (through a [`PointLight`]) and shows up, with all its reflections, in the mirrors.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct Lamp {
    pub color: Color,
    /// Luminous power in lumens.
    pub intensity: f32,
    /// Radius of the visible bulb.
    pub radius: f32,
}

impl Default for Lamp {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            intensity: 20_000.0,
            radius: 0.05,
        }
    }
}

/// Everything the shader needs to know about the scene, as one uniform block.
/// Field order and array sizes must match `HalfMirror` in the shader.
#[derive(ShaderType, Clone, Debug)]
pub struct MirrorScene {
    /// Node centers (xyz).
    pub vertices: [Vec4; 20],
    /// Edges as vertex index pairs (xy).
    pub edges: [UVec4; 30],
    /// Edge direction, first to second vertex (xyz), and length (w).
    pub edge_axes: [Vec4; 30],
    /// Face planes: outward normal (xyz) and distance from the origin (w).
    pub planes: [Vec4; 12],
    /// Lamp center (xyz) and bulb radius (w).
    pub lamp_pos: [Vec4; MAX_LAMPS],
    /// Lamp color, linear (rgb), and lighting strength (w).
    pub lamp_color: [Vec4; MAX_LAMPS],
    /// Edge LED colors, linear (rgb), indexed `edge * LEDS_PER_EDGE + i`.
    pub led_color: [Vec4; LED_COUNT],
    /// What a ray sees when it leaves the dodecahedron and hits nothing, linear rgb.
    pub background: Vec4,
    /// Direction towards the camera's light (xyz) and its strength (w).
    pub headlight: Vec4,
    /// Albedo of the nodes, linear rgb.
    pub node_color: Vec4,
    /// Albedo of the edges, linear rgb.
    pub edge_color: Vec4,
    /// Fraction of light reflected at each face, 0..=1; the rest passes through.
    pub reflectivity: f32,
    pub edge_radius: f32,
    pub node_radius: f32,
    /// Uniform light reaching nodes and edges from all directions.
    pub ambient: f32,
    /// How many times a ray may reflect inside before it is dropped.
    pub max_bounces: u32,
    pub lamp_count: u32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct HalfMirrorMaterial {
    #[uniform(0)]
    pub scene: MirrorScene,
}

impl Material for HalfMirrorMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/half_mirror.wesl".into()
    }

    /// The shader outputs `rgb = light it computed itself` and `alpha = 1 − weight of
    /// what is behind`, so the GPU blend `rgb + (1 − alpha) · behind` is the full answer.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
}

/// Settings for [`HalfMirrorMaterial::new`].
pub struct MirrorSettings {
    pub reflectivity: f32,
    pub max_bounces: u32,
    pub edge_radius: f32,
    pub node_radius: f32,
    pub node_color: Color,
    pub edge_color: Color,
    pub background: Color,
}

impl HalfMirrorMaterial {
    pub fn new(d: &Dodecahedron, s: &MirrorSettings) -> Self {
        let lin = |c: Color| Vec4::from_array(c.to_linear().to_f32_array());
        Self {
            scene: MirrorScene {
                vertices: std::array::from_fn(|i| d.vertices[i].extend(1.0)),
                edges: std::array::from_fn(|i| {
                    let (a, b) = d.edges[i];
                    UVec4::new(a as u32, b as u32, 0, 0)
                }),
                edge_axes: std::array::from_fn(|i| {
                    let (a, b) = d.edges[i];
                    let v = d.vertices[b] - d.vertices[a];
                    v.normalize().extend(v.length())
                }),
                planes: std::array::from_fn(|i| d.faces[i].normal.extend(d.inradius)),
                lamp_pos: [Vec4::ZERO; MAX_LAMPS],
                lamp_color: [Vec4::ZERO; MAX_LAMPS],
                led_color: [Vec4::ZERO; LED_COUNT],
                background: lin(s.background),
                headlight: Vec4::new(0.0, 1.0, 0.0, 1.2),
                node_color: lin(s.node_color),
                edge_color: lin(s.edge_color),
                reflectivity: s.reflectivity.clamp(0.0, 1.0),
                edge_radius: s.edge_radius,
                node_radius: s.node_radius,
                ambient: 0.6,
                max_bounces: s.max_bounces,
                lamp_count: 0,
            },
        }
    }
}

pub struct MirrorPlugin;

impl Plugin for MirrorPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<HalfMirrorMaterial>::default())
            .init_resource::<Leds>()
            .add_systems(Update, spawn_lamp_visuals)
            // Read `GlobalTransform`s after Bevy has propagated them this frame.
            .add_systems(
                PostUpdate,
                sync_mirror_scene.after(TransformSystems::Propagate),
            );
    }
}

/// Gives each new [`Lamp`] a real light and a visible bulb.
fn spawn_lamp_visuals(
    mut commands: Commands,
    lamps: Query<(Entity, &Lamp), Added<Lamp>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, lamp) in &lamps {
        commands.entity(entity).insert((
            PointLight {
                color: lamp.color,
                intensity: lamp.intensity,
                ..default()
            },
            Mesh3d(meshes.add(Sphere::new(lamp.radius).mesh().ico(3).unwrap())),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: lamp.color,
                unlit: true,
                ..default()
            })),
        ));
    }
}

/// Copies the lamps, LED colors and the camera light's direction into every mirror material.
///
/// The material uniforms are large (the LED array alone is 420 × 16 bytes), so only
/// mark them dirty when something the shader reads has actually changed.
fn sync_mirror_scene(
    lamps: Query<(&Lamp, &GlobalTransform)>,
    leds: Res<Leds>,
    headlights: Query<(&DirectionalLight, &GlobalTransform)>,
    mirrors: Query<&MeshMaterial3d<HalfMirrorMaterial>>,
    mut materials: ResMut<Assets<HalfMirrorMaterial>>,
    mut warned: Local<bool>,
    mut initialized: Local<bool>,
) {
    let count = lamps.iter().len();
    if count > MAX_LAMPS && !*warned {
        warn!("{count} lamps, but the mirror shader only shows the first {MAX_LAMPS}");
        *warned = true;
    }

    let mut lamp_pos = [Vec4::ZERO; MAX_LAMPS];
    let mut lamp_color = [Vec4::ZERO; MAX_LAMPS];
    for (i, (lamp, transform)) in lamps.iter().take(MAX_LAMPS).enumerate() {
        lamp_pos[i] = transform.translation().extend(lamp.radius);
        let c = lamp.color.to_linear();
        lamp_color[i] = Vec4::new(c.red, c.green, c.blue, lamp.intensity * LUMENS_TO_SHADER);
    }

    let headlight = headlights
        .iter()
        .next()
        // A light shines along its forward axis; the shader wants the direction towards it.
        .map(|(_, t)| (-t.forward().as_vec3()).extend(1.2));
    let led_dirty = leds.is_changed() || !*initialized;

    for handle in &mirrors {
        let Some(material) = materials.get(&handle.0) else {
            continue;
        };
        let scene = &material.scene;
        let lamps_dirty = scene.lamp_count != count.min(MAX_LAMPS) as u32
            || scene.lamp_pos != lamp_pos
            || scene.lamp_color != lamp_color;
        let headlight_dirty = headlight.is_some_and(|h| scene.headlight != h);
        if !lamps_dirty && !headlight_dirty && !led_dirty {
            continue;
        }

        let Some(mut material) = materials.get_mut(&handle.0) else {
            continue;
        };
        let scene = &mut material.scene;
        if lamps_dirty {
            scene.lamp_count = count.min(MAX_LAMPS) as u32;
            scene.lamp_pos = lamp_pos;
            scene.lamp_color = lamp_color;
        }
        if let Some(h) = headlight {
            scene.headlight = h;
        }
        if led_dirty {
            for (dst, c) in scene.led_color.iter_mut().zip(&leds.colors) {
                *dst = c.to_vec4();
            }
        }
    }
    if led_dirty {
        *initialized = true;
    }
}
