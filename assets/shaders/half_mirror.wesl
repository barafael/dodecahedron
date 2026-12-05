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
//!   - nodes, edges, LEDs and lamps stop the ray.
//!
//! Edges are rectangular bars, not cylinders: their flat inner face (the one
//! towards the center) hides the LEDs from the glancing rays that would
//! otherwise see every dot a second time through an adjacent mirror.
//!
//! The LEDs are 14 dots on that inner face, evenly spaced between the edge's two
//! nodes. Only their colors are passed in; their positions follow from the edge
//! and the node and edge radii.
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
const LEDS_PER_EDGE: u32 = 14u;
const LED_COUNT: u32 = 420u;
/// LED radius relative to the edge radius. Below sin(dihedral angle / 2) ≈ 0.85,
/// so an LED never pokes through the faces next to its edge.
const LED_RADIUS_SCALE: f32 = 0.7;
const NO_HIT: f32 = 1e30;
const EPS: f32 = 1e-4;
/// Stop tracing once this little light is left on the ray.
const MIN_THROUGHPUT: f32 = 1e-3;

const KIND_NONE: u32 = 0u;
const KIND_NODE: u32 = 1u;
const KIND_EDGE: u32 = 2u;
const KIND_LAMP: u32 = 3u;
const KIND_LED: u32 = 4u;

struct HalfMirror {
    vertices: array<vec4<f32>, 20>,
    edges: array<vec4<u32>, 30>,
    edge_axes: array<vec4<f32>, 30>,
    planes: array<vec4<f32>, 12>,
    lamp_pos: array<vec4<f32>, MAX_LAMPS>,
    lamp_color: array<vec4<f32>, MAX_LAMPS>,
    led_color: array<vec4<f32>, LED_COUNT>,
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
/// A ray starting inside the sphere returns where it exits.
fn sphere(ro: vec3<f32>, rd: vec3<f32>, center: vec3<f32>, radius: f32) -> f32 {
    let oc = ro - center;
    let b = dot(oc, rd);
    let c = dot(oc, oc) - radius * radius;
    let h = b * b - c;
    if h < 0.0 {
        return NO_HIT;
    }
    let s = sqrt(h);
    if c < 0.0 {
        // The origin is inside: the near root is behind us, so use the far one.
        let t = -b + s;
        return select(NO_HIT, t, t > EPS);
    }
    let t = -b - s;
    return select(NO_HIT, t, t > EPS);
}

/// Distance along the ray to where it enters the rectangular bar from `pa` to
/// `pb`, with half-width `half_width` tangentially and `half_depth` radially, or
/// NO_HIT.
fn bar_edge(
    ro: vec3<f32>, rd: vec3<f32>, pa: vec3<f32>, pb: vec3<f32>,
    half_width: f32, half_depth: f32,
) -> f32 {
    let ba = pb - pa;
    let len = length(ba);
    if len <= 0.0 {
        return NO_HIT;
    }
    let u = ba / len;
    let outward = normalize(pa + pb);
    let tangent = normalize(cross(u, outward));
    let p = ro - (pa + pb) * 0.5;
    let lo = vec3(dot(p, tangent), dot(p, u), dot(p, outward));
    let ld = vec3(dot(rd, tangent), dot(rd, u), dot(rd, outward));
    let half = vec3(half_width, len * 0.5, half_depth);
    // Slab method. Dividing by zero gives ±inf, which min/max handle.
    let inv = 1.0 / ld;
    let t0 = (-half - lo) * inv;
    let t1 = (half - lo) * inv;
    let t_near = max(max(min(t0.x, t1.x), min(t0.y, t1.y)), min(t0.z, t1.z));
    let t_far = min(min(max(t0.x, t1.x), max(t0.y, t1.y)), max(t0.z, t1.z));
    if t_far <= EPS {
        return NO_HIT;
    }
    if t_near > EPS {
        return t_near;
    }
    // The ray starts inside the bar: use where it leaves.
    return t_far;
}

/// Outward normal of the rectangular bar of edge `index` at point `p`.
fn bar_normal(index: u32, p: vec3<f32>) -> vec3<f32> {
    let e = m.edges[index];
    let a = m.vertices[e.x].xyz;
    let b = m.vertices[e.y].xyz;
    let ba = b - a;
    let u = ba / length(ba);
    let outward = normalize(a + b);
    let tangent = normalize(cross(u, outward));
    let off = p - (a + b) * 0.5;
    let local = vec3(dot(off, tangent), dot(off, u), dot(off, outward));
    // The face whose slab the point is nearest to.
    let dx = m.edge_radius - abs(local.x);
    let dy = length(ba) * 0.5 - abs(local.y);
    let dz = m.edge_radius - abs(local.z);
    if dy < dx && dy < dz {
        return u * sign(local.y);
    }
    if dz < dx {
        return outward * sign(local.z);
    }
    return tangent * sign(local.x);
}

/// Nearest LED of edge `edge` (from node `a` to node `b`, direction `u`, length
/// `len`) along the ray.
///
/// The edge's LEDs sit on a line parallel to it, so rather than testing all 14,
/// find where the ray passes closest to that line and test the LEDs around there.
fn edge_leds(
    ro: vec3<f32>, rd: vec3<f32>, edge: u32, a: vec3<f32>, b: vec3<f32>, u: vec3<f32>, len: f32,
) -> Hit {
    var hit = Hit(NO_HIT, KIND_NONE, 0u);
    let spacing = (len - 2.0 * m.node_radius) / f32(LEDS_PER_EDGE);
    if spacing <= 0.0 || m.edge_radius <= 0.0 {
        return hit;
    }
    // Keep LEDs distinct even when thick edges make the spacing smaller than the
    // LED radius would otherwise be.
    let radius = min(m.edge_radius * LED_RADIUS_SCALE, spacing * 0.45);
    // The edge's midpoint points away from the center, so the inner side is opposite it.
    let origin = a - normalize(a + b) * m.edge_radius;

    // Closest approach of the ray's line to the LED line.
    let w = ro - origin;
    let n = cross(rd, u);
    let nn = dot(n, n);
    if nn > 1e-8 && abs(dot(w, n)) > radius * sqrt(nn) {
        return hit; // passes too far from every LED of this edge
    }
    let b_ = dot(rd, u);
    let along = select(dot(u, w), (dot(u, w) - b_ * dot(rd, w)) / (1.0 - b_ * b_), nn > 1e-8);
    let nearest = i32(round((along - m.node_radius) / spacing - 0.5));

    // Test every LED close enough to the ray to possibly be the nearest hit.
    let span = 1 + i32(ceil(radius / spacing));
    for (var k = nearest - span; k <= nearest + span; k++) {
        if k < 0 || k >= i32(LEDS_PER_EDGE) {
            continue;
        }
        let center = origin + u * (m.node_radius + (f32(k) + 0.5) * spacing);
        let t = sphere(ro, rd, center, radius);
        if t < hit.t {
            hit = Hit(t, KIND_LED, edge * LEDS_PER_EDGE + u32(k));
        }
    }
    return hit;
}

/// Nearest node, edge, LED or lamp along the ray.
fn nearest_object(ro: vec3<f32>, rd: vec3<f32>) -> Hit {
    var hit = Hit(NO_HIT, KIND_NONE, 0u);
    for (var i = 0u; i < 20u; i++) {
        let t = sphere(ro, rd, m.vertices[i].xyz, m.node_radius);
        if t < hit.t {
            hit = Hit(t, KIND_NODE, i);
        }
    }
    // An edge and its LEDs lie within this distance of the edge's axis.
    let reach = m.edge_radius * (1.0 + LED_RADIUS_SCALE);
    for (var i = 0u; i < 30u; i++) {
        let e = m.edges[i];
        let a = m.vertices[e.x].xyz;
        let axis = m.edge_axes[i];
        // Cheap reject: the ray's line passes farther than `reach` from the axis line.
        let n = cross(rd, axis.xyz);
        let wn = dot(ro - a, n);
        if wn * wn > reach * reach * dot(n, n) {
            continue;
        }
        let b = m.vertices[e.y].xyz;
        let t = bar_edge(ro, rd, a, b, m.edge_radius, m.edge_radius);
        if t < hit.t {
            hit = Hit(t, KIND_EDGE, i);
        }
        let led = edge_leds(ro, rd, i, a, b, axis.xyz, axis.w);
        if led.t < hit.t {
            hit = led;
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
        case KIND_LED: {
            return m.led_color[hit.index].rgb;
        }
        case KIND_NODE: {
            let n = normalize(p - m.vertices[hit.index].xyz);
            return m.node_color.rgb * irradiance(p, n);
        }
        case KIND_EDGE: {
            return m.edge_color.rgb * irradiance(p, bar_normal(hit.index, p));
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
