//! Geometry of a regular dodecahedron centered at the origin
//! (circumradius √3, edge length 2/φ).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;

const PHI: f32 = 1.618_034;

pub struct Dodecahedron {
    /// The 20 corners.
    // TODO: known sizes. Make arrays in this datastructure instead.
    pub vertices: Vec<Vec3>,
    /// The 30 edges, as index pairs into `vertices`.
    pub edges: Vec<(usize, usize)>,
    /// The 12 faces: outward unit normal, distance from the origin (inradius),
    /// and the 5 corner indices in counter-clockwise order seen from outside.
    // TODO: why store distance? Should be constant for all faces?
    pub faces: Vec<Face>,
}

pub struct Face {
    pub normal: Vec3,
    pub distance: f32,
    pub corners: [usize; 5],
}

impl Dodecahedron {
    pub fn new() -> Self {
        let vertices = vertices();
        let edges = edges(&vertices);
        let faces = faces(&vertices);
        Self {
            vertices,
            edges,
            faces,
        }
    }

    /// A mesh of the 12 pentagonal faces, wound counter-clockwise seen from outside.
    /// Each face has its own vertices so normals are flat.
    pub fn face_mesh(&self) -> Mesh {
        let mut positions = Vec::with_capacity(60);
        let mut normals = Vec::with_capacity(60);
        let mut indices = Vec::with_capacity(12 * 9);
        for face in &self.faces {
            let base = positions.len() as u32;
            for &c in &face.corners {
                positions.push(self.vertices[c].to_array());
                normals.push(face.normal.to_array());
            }
            // Triangle fan over the convex pentagon.
            for k in 1..4 {
                indices.extend([base, base + k, base + k + 1]);
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
    }
}

fn vertices() -> Vec<Vec3> {
    let inv = 1.0 / PHI;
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
            v.push(Vec3::new(0.0, a * inv, b * PHI));
            v.push(Vec3::new(a * inv, b * PHI, 0.0));
            v.push(Vec3::new(a * PHI, 0.0, b * inv));
        }
    }
    v
}

/// Every pair of vertices exactly one edge length apart.
fn edges(verts: &[Vec3]) -> Vec<(usize, usize)> {
    let edge_len = 2.0 / PHI;
    let mut edges = Vec::new();
    for i in 0..verts.len() {
        for j in (i + 1)..verts.len() {
            if (verts[i].distance(verts[j]) - edge_len).abs() < 1e-3 {
                edges.push((i, j));
            }
        }
    }
    assert_eq!(edges.len(), 30);
    edges
}

/// Face normals point at the 12 vertices of the dual icosahedron: (0, ±φ, ±1) and its cyclic permutations.
fn faces(verts: &[Vec3]) -> Vec<Face> {
    let mut normals = Vec::with_capacity(12);
    for a in [-1.0, 1.0] {
        for b in [-1.0, 1.0] {
            normals.push(Vec3::new(0.0, a * PHI, b).normalize());
            normals.push(Vec3::new(a * PHI, b, 0.0).normalize());
            normals.push(Vec3::new(b, 0.0, a * PHI).normalize());
        }
    }
    normals
        .into_iter()
        .map(|normal| {
            // The face's corners are the 5 vertices furthest along its normal.
            let distance = verts.iter().map(|v| v.dot(normal)).fold(f32::MIN, f32::max);
            let mut corners: Vec<usize> = (0..verts.len())
                .filter(|&i| (verts[i].dot(normal) - distance).abs() < 1e-3)
                .collect();
            assert_eq!(corners.len(), 5);
            // Sort by angle around the normal: increasing angle in the (u, n × u) basis is
            // counter-clockwise when looking at the face from outside.
            let center = normal * distance;
            let u = (verts[corners[0]] - center).normalize();
            let w = normal.cross(u);
            let angle = |i: usize| {
                let d = verts[i] - center;
                d.dot(w).atan2(d.dot(u))
            };
            corners.sort_by(|&a, &b| angle(a).total_cmp(&angle(b)));
            Face {
                normal,
                distance,
                corners: corners.try_into().unwrap(),
            }
        })
        .collect()
}
