//! The LEDs: 14 dots of light on the inner side (the side facing the center) of
//! each of the 30 edges, 420 in all.
//!
//! They live only in the mirror shader, which places them on the edges and draws
//! them together with all their reflections. Their colors come from the [`Leds`]
//! resource: change any LED at any time, e.g. from an animation system, and the
//! shader shows it on the next frame.

use bevy::prelude::*;

pub const LEDS_PER_EDGE: usize = 14;
pub const EDGE_COUNT: usize = 30;
pub const LED_COUNT: usize = EDGE_COUNT * LEDS_PER_EDGE;

/// The color of every LED. Components above 1.0 make an LED brighter than white,
/// which keeps it bright in its dimmer reflections. Black is off.
///
/// Edges are numbered as in [`Dodecahedron::edges`](crate::geometry::Dodecahedron);
/// LED 0 of an edge sits next to the edge's first vertex.
#[derive(Resource, Clone, Debug)]
pub struct Leds {
    /// Indexed `edge * LEDS_PER_EDGE + led`.
    pub colors: [LinearRgba; LED_COUNT],
}

impl Default for Leds {
    fn default() -> Self {
        Self {
            colors: [LinearRgba::rgb(3.0, 2.0, 1.0); LED_COUNT],
        }
    }
}
