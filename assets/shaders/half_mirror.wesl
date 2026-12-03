//! Inward-facing half-reflective mirrors on the faces of a dodecahedron.
//!
//! Runs on the outward-facing (camera-facing) faces. From each fragment a ray is
//! traced into the dodecahedron:
//!
//!   - entering through a face, a fraction (1 − r) of the light gets through
//!     (the outer side does not reflect);
//!   - at every face met from inside, a fraction r is reflected back in and
//!     (1 − r) leaves; whatever lies outside along that direction is seen
//!     through the mirror;
//!   - nodes, edges and lamps stop the ray.
//!
//! Output is premultiplied: rgb is the light computed here, and alpha is
//! 1 − (weight of the framebuffer behind). The framebuffer behind already holds
//! exactly what the straight-through ray would see (the far side of the
//! real scene), so that path is left to the GPU blend.

import bevy_pbr::render::{
    mesh_view_bindings::view,
    forward_io::VertexOutput,
};

const MAX_LAMPS: u32 = 16u;
const NO_HIT: f32 = 1e30;
const EPS: f32 = 1e-4;
/// Stop tracing once this little light is left on the ray.
const MIN_THROUGHPUT: f32 = 1e-3;

const KIND_NONE: u32 = 0u;
const KIND_NODE: u32 = 1u;
const KIND_EDGE: u32 = 2u;
const KIND_LAMP: u32 = 3u;

struct HalfMirror {
    vertices: array<vec4<f32>, 20>,
    edges: array<vec4<u32>, 30>,
    planes: array<vec4<f32>, 12>,
    lamp_pos: array<vec4<f32>, MAX_LAMPS>,
    lamp_color: array<vec4<f32>, MAX_LAMPS>,
    background: vec4<f32>,
    headlight: vec4<f32>,
    node_color: vec4<f32>,
    edge_color: vec4<f32>,
    reflectivity: f32,
    edge_radius: f32,
    node_radius: f32,
    ambient: f32,
    max_bounces: u32,
    lamp_count: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> m: HalfMirror;

struct Hit {
    t: f32,
    kind: u32,
    index: u32,
}

/// Distance along the ray to where it enters the sphere, or NO_HIT.
/// Rays starting inside the sphere don't count as hitting it.
fn sphere(ro: vec3<f32>, rd: vec3<f32>, center: vec3<f32>, radius: f32) -> f32 {
    let oc = ro - center;
    let b = dot(oc, rd);
    let c = dot(oc, oc) - radius * radius;
    let h = b * b - c;
    if h < 0.0 {
        return NO_HIT;
    }
    let t = -b - sqrt(h);
    return select(NO_HIT, t, t > EPS);
}

/// Distance along the ray to where it enters the capsule (cylinder pa→pb with
/// rounded ends), or NO_HIT. After Inigo Quilez.
fn capsule(ro: vec3<f32>, rd: vec3<f32>, pa: vec3<f32>, pb: vec3<f32>, radius: f32) -> f32 {
    let ba = pb - pa;
    let oa = ro - pa;
    let baba = dot(ba, ba);
    let bard = dot(ba, rd);
    let baoa = dot(ba, oa);
    let rdoa = dot(rd, oa);
    let oaoa = dot(oa, oa);
    let a = baba - bard * bard;
    let b = baba * rdoa - baoa * bard;
    let c = baba * oaoa - baoa * baoa - radius * radius * baba;
    let h = b * b - a * c;
    if h < 0.0 {
        return NO_HIT;
    }
    let t = (-b - sqrt(h)) / a;
    let y = baoa + t * bard;
    if y > 0.0 && y < baba {
        return select(NO_HIT, t, t > EPS);
    }
    // Hit one of the rounded ends instead.
    return sphere(ro, rd, select(pb, pa, y <= 0.0), radius);
}

/// Nearest node, edge or lamp along the ray.
fn nearest_object(ro: vec3<f32>, rd: vec3<f32>) -> Hit {
    var hit = Hit(NO_HIT, KIND_NONE, 0u);
    for (var i = 0u; i < 20u; i++) {
        let t = sphere(ro, rd, m.vertices[i].xyz, m.node_radius);
        if t < hit.t {
            hit = Hit(t, KIND_NODE, i);
        }
    }
    for (var i = 0u; i < 30u; i++) {
        let e = m.edges[i];
        let t = capsule(ro, rd, m.vertices[e.x].xyz, m.vertices[e.y].xyz, m.edge_radius);
        if t < hit.t {
            hit = Hit(t, KIND_EDGE, i);
        }
    }
    for (var i = 0u; i < min(m.lamp_count, MAX_LAMPS); i++) {
        let t = sphere(ro, rd, m.lamp_pos[i].xyz, m.lamp_pos[i].w);
        if t < hit.t {
            hit = Hit(t, KIND_LAMP, i);
        }
    }
    return hit;
}

/// Light arriving at a point with normal `n` (no shadows).
fn irradiance(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var light = vec3(m.ambient) + m.headlight.w * max(dot(n, m.headlight.xyz), 0.0);
    for (var i = 0u; i < min(m.lamp_count, MAX_LAMPS); i++) {
        let to_lamp = m.lamp_pos[i].xyz - p;
        let d2 = max(dot(to_lamp, to_lamp), 1e-4);
        let ndotl = max(dot(n, to_lamp * inverseSqrt(d2)), 0.0);
        light += m.lamp_color[i].rgb * m.lamp_color[i].w * ndotl / d2;
    }
    return light;
}

/// Color of whatever the ray hit.
fn shade(hit: Hit, ro: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
    let p = ro + rd * hit.t;
    switch hit.kind {
        case KIND_LAMP: {
            return m.lamp_color[hit.index].rgb;
        }
        case KIND_NODE: {
            let n = normalize(p - m.vertices[hit.index].xyz);
            return m.node_color.rgb * irradiance(p, n);
        }
        case KIND_EDGE: {
            let e = m.edges[hit.index];
            let a = m.vertices[e.x].xyz;
            let ba = m.vertices[e.y].xyz - a;
            let closest = a + ba * clamp(dot(p - a, ba) / dot(ba, ba), 0.0, 1.0);
            let n = normalize(p - closest);
            return m.edge_color.rgb * irradiance(p, n);
        }
        default: {
            return m.background.rgb;
        }
    }
}

/// Where a ray leaving through a face goes: a lamp outside, or the background.
fn outside(ro: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
    var hit = Hit(NO_HIT, KIND_NONE, 0u);
    for (var i = 0u; i < min(m.lamp_count, MAX_LAMPS); i++) {
        let t = sphere(ro, rd, m.lamp_pos[i].xyz, m.lamp_pos[i].w);
        if t < hit.t {
            hit = Hit(t, KIND_LAMP, i);
        }
    }
    return shade(hit, ro, rd);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let r = m.reflectivity;
    var ro = in.world_position.xyz;
    var rd = normalize(ro - view.world_position);

    var color = vec3(0.0);
    // How much light is still travelling along the current ray.
    var throughput = 1.0 - r;
    // Weight of the framebuffer behind this fragment in the final pixel.
    var behind = 0.0;

    for (var bounce = 0u; bounce <= m.max_bounces; bounce++) {
        let hit = nearest_object(ro, rd);

        // The face where the ray would leave the (convex) dodecahedron.
        var t_exit = NO_HIT;
        var exit_face = 0u;
        for (var i = 0u; i < 12u; i++) {
            let n = m.planes[i].xyz;
            let dn = dot(n, rd);
            if dn > 0.0 {
                let t = (m.planes[i].w - dot(n, ro)) / dn;
                if t > EPS && t < t_exit {
                    t_exit = t;
                    exit_face = i;
                }
            }
        }

        if hit.t < t_exit {
            color += throughput * shade(hit, ro, rd);
            throughput = 0.0;
            break;
        }

        let p = ro + rd * t_exit;
        if bounce == 0u {
            // Straight through: the real scene behind is already in the framebuffer.
            behind = throughput * (1.0 - r);
        } else {
            color += throughput * (1.0 - r) * outside(p, rd);
        }

        throughput *= r;
        if throughput < MIN_THROUGHPUT {
            break;
        }
        ro = p;
        rd = reflect(rd, m.planes[exit_face].xyz);
    }

    return vec4(color, 1.0 - behind);
}
