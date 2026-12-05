//! A sphere whose surface is a half-reflecting mirror and also radiates light
//! of a different color at every point.
//!
//! The sphere is drawn with [`SphereMirrorMaterial`], whose fragment shader
//! (`assets/shaders/sphere_mirror.wesl`) traces a camera ray into it. The outer
//! surface shows its own emission and transmits `1 - reflectivity` of the light
//! into the sphere. Each inner-surface hit adds that point's emission, weighted
//! by the light still travelling inside, and reflects a fraction `reflectivity`
//! back in, so the glowing surface appears repeatedly, like an infinity mirror
//! with a curved wall.
//!
//! The surface does not reflect the outside world; it only transmits the
//! interior and shows its own emission.

use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

/// Everything the shader needs, as one uniform block. Field order and types
/// must match `SphereMirror` in the shader.
#[derive(ShaderType, Clone, Debug)]
pub struct SphereMirrorScene {
    /// What a ray sees outside the sphere.
    pub background: Vec4,
    /// Fraction of light reflected at the surface, 0..=1.
    pub reflectivity: f32,
    /// How fast the color field moves, in turns per second.
    pub emission_speed: f32,
    /// Spatial frequency of the color field.
    pub emission_scale: f32,
    /// Linear brightness of the emitted light.
    pub emission_strength: f32,
    /// How many times a ray may reflect inside before it is dropped.
    pub max_bounces: u32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct SphereMirrorMaterial {
    #[uniform(0)]
    pub scene: SphereMirrorScene,
}

impl Material for SphereMirrorMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/sphere_mirror.wesl".into()
    }
}

pub struct SphereMirrorPlugin;

impl Plugin for SphereMirrorPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SphereMirrorMaterial>::default());
    }
}
