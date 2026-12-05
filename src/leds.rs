//! The LEDs: 14 dots of light on the inner face (the side facing the center) of
//! each of the 30 edges, 420 in all.
//!
//! They live only in the mirror shader, which places them on the inner face of
//! the rectangular edge bars and draws them together with all their reflections.
//! Their colors come from the [`Leds`] resource, which [`LedsPlugin`] animates as
//! a rainbow flowing along the edges.

use bevy::prelude::*;

pub const LEDS_PER_EDGE: usize = 14;
pub const EDGE_COUNT: usize = 30;
pub const LED_COUNT: usize = EDGE_COUNT * LEDS_PER_EDGE;

/// How many turns around the color wheel the pattern makes per second.
const HUE_SPEED: f32 = 0.15;
/// Hue offset between neighbouring edges.
const HUE_PER_EDGE: f32 = 0.02;
/// Hue offset between neighbouring LEDs on the same edge.
const HUE_PER_LED: f32 = 0.045;
/// Linear brightness multiplier, so LEDs stay bright in dim reflections.
const BRIGHTNESS: f32 = 2.0;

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

pub struct LedsPlugin;

impl Plugin for LedsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Leds>()
            .add_systems(Update, animate_leds);
    }
}

/// Runs a rainbow along every edge. The per-edge and per-LED hue offsets make
/// the pattern spiral around the dodecahedron as time advances.
fn animate_leds(time: Res<Time>, mut leds: ResMut<Leds>) {
    let now = time.elapsed_secs();
    for (index, color) in leds.colors.iter_mut().enumerate() {
        *color = led_color(index, now);
    }
}

/// Color of LED `index` at `time` seconds.
fn led_color(index: usize, time: f32) -> LinearRgba {
    let edge = index / LEDS_PER_EDGE;
    let led = index % LEDS_PER_EDGE;
    // `hue` is a fraction of a turn; Bevy's HSL takes degrees.
    let hue = (time * HUE_SPEED + edge as f32 * HUE_PER_EDGE + led as f32 * HUE_PER_LED).fract();
    let linear = Color::hsl(hue * 360.0, 0.9, 0.55).to_linear();
    LinearRgba::rgb(
        linear.red * BRIGHTNESS,
        linear.green * BRIGHTNESS,
        linear.blue * BRIGHTNESS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_cycle_over_time() {
        assert_ne!(led_color(0, 0.0), led_color(0, 2.0));
    }

    #[test]
    fn neighbors_have_different_hues() {
        assert_ne!(led_color(0, 0.0), led_color(1, 0.0));
    }
}
