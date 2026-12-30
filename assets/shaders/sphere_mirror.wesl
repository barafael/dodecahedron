//! A sphere of half-reflecting mirror that radiates light of a different color
//! at every point.
//!
//! The sphere is centered at the origin with radius [`RADIUS`]. From each
//! fragment the camera ray is traced analytically:
//!
//!   - the outer surface shows its own emission and transmits `1 - reflectivity`
//!     of the light into the sphere;
//!   - each inner-surface hit adds that point's emission, weighted by the light
//!     still travelling inside, and reflects a fraction `reflectivity` of that
//!     light back into the sphere;
//!   - a ray inside a sphere always hits the opposite side after
//!     `t = -2 p · d`, so no general intersection routine is needed.
//!
//! The emission color is a smooth, time-varying HSV field on the sphere, so
//! every point has its own hue. Because the walls are mirrors, the glow is
//! seen repeatedly at different points of the surface.

import bevy_pbr::render::{
    mesh_view_bindings::{globals, view},
    forward_io::VertexOutput,
};

/// Radius of the sphere. The mesh in `main.rs` uses the same radius.
const RADIUS: f32 = 1.0;
/// Stop tracing once this little light is left on the ray.
const MIN_THROUGHPUT: f32 = 1e-3;

struct SphereMirror {
    background: vec4<f32>,
    reflectivity: f32,
    emission_speed: f32,
    emission_scale: f32,
    emission_strength: f32,
    max_bounces: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> m: SphereMirror;

/// Hue in turns to a full-value RGB color.
fn hsv(h: f32, s: f32, v: f32) -> vec3<f32> {
    let k = vec3<f32>(1.0, 2.0 / 3.0, 1.0 / 3.0);
    let p = abs(fract(vec3<f32>(h) + k) * 6.0 - vec3<f32>(3.0));
    return v * mix(
        vec3<f32>(1.0),
        clamp(p - vec3<f32>(1.0), vec3<f32>(0.0), vec3<f32>(1.0)),
        vec3<f32>(s),
    );
}

/// Color radiated by the surface with outward normal `n`.
fn emission(n: vec3<f32>) -> vec3<f32> {
    let t = globals.time * m.emission_speed;
    let s = m.emission_scale;
    // Three incommensurate waves make a smooth field without a visible seam.
    let wave = 0.5
        + 0.30 * sin(s * 1.7 * n.x + t)
        + 0.22 * sin(s * 2.3 * n.y - 0.8 * t + 1.7)
        + 0.18 * sin(s * 1.1 * n.z + 1.3 * t + 3.1);
    return hsv(fract(wave), 0.9, m.emission_strength);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ro = view.world_position;
    let r = m.reflectivity;

    // Where the camera ray enters the sphere. The mesh is only the window; the
    // actual surface position comes from this intersection.
    let rd = normalize(in.world_position.xyz - ro);
    let b = dot(ro, rd);
    let c = dot(ro, ro) - RADIUS * RADIUS;
    let h = b * b - c;
    if h < 0.0 {
        return vec4(m.background.rgb, 1.0);
    }
    var p = ro + rd * (-b - sqrt(h));

    // The outside of the shell glows with the same field that is seen through
    // the half mirror from inside.
    var color = emission(normalize(p));
    var throughput = 1.0 - r;
    var ray = rd;

    // Move to the first hit on the inner surface.
    p += ray * (-2.0 * dot(p, ray));

    for (var bounce = 0u; bounce <= m.max_bounces; bounce++) {
        let n = normalize(p);
        // Emission from the inner surface, on its way out through the shell.
        color += throughput * emission(n);
        throughput *= r;
        if throughput < MIN_THROUGHPUT {
            break;
        }
        // Reflect and hit the opposite side of the sphere.
        ray = reflect(ray, n);
        p += ray * (-2.0 * dot(p, ray));
    }

    return vec4(color, 1.0);
}
