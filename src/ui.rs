//! The on-screen UI: Bevy's FPS overlay in the top left corner and, below it, a
//! Feathers panel with sliders for the live-adjustable parameters in [`Config`].
//!
//! The sliders only write to [`Config`]; `apply_config` in `main.rs` carries the
//! changes over to the scene.

use bevy::dev_tools::fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin};
use bevy::feathers::{
    FeathersPlugins,
    controls::FeathersSlider,
    dark_theme::create_dark_theme,
    display::label,
    theme::{ThemeBackgroundColor, UiTheme},
    tokens,
};
use bevy::prelude::*;
use bevy::ui_widgets::{SliderPrecision, SliderStep, SliderValue, ValueChange};

use crate::{
    Config, MAX_BOUNCES, MAX_EMISSION_SCALE, MAX_EMISSION_SPEED, MAX_EMISSION_STRENGTH,
    MIN_EMISSION_SCALE, MIN_EMISSION_SPEED, MIN_EMISSION_STRENGTH,
};

/// Font size of the FPS overlay (Bevy's default).
const FPS_FONT_SIZE: f32 = 32.0;

/// Bevy's FPS overlay hard-codes the frame-time graph to a 20 px font size,
/// independently of the overlay text size.
const FPS_GRAPH_FONT_SIZE: f32 = 20.0;

/// The panel starts just below the FPS overlay, which is one line of text (Bevy's
/// default line height is 1.2 × the font size) above a frame time graph that Bevy
/// sizes at 2 × its own graph font size.
const PANEL_TOP: f32 = FPS_FONT_SIZE * 1.2 + FPS_GRAPH_FONT_SIZE * 2.0 + 10.0;

pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            FeathersPlugins,
            FpsOverlayPlugin {
                config: FpsOverlayConfig {
                    text_config: TextFont::from_font_size(FPS_FONT_SIZE),
                    ..default()
                },
            },
        ))
        .insert_resource(UiTheme(create_dark_theme()))
        .add_systems(Startup, spawn_panel);
    }
}

/// Describes one slider: its label, range, step, displayed decimals, and which
/// [`Config`] field it controls.
struct Param {
    name: &'static str,
    min: f32,
    max: f32,
    step: f32,
    precision: i32,
    get: fn(&Config) -> f32,
    set: fn(&mut Config, f32),
}

const PARAMS: &[Param] = &[
    Param {
        name: "Reflectivity",
        min: 0.0,
        max: 1.0,
        step: 0.01,
        precision: 2,
        get: |c| c.reflectivity,
        set: |c, v| c.reflectivity = v,
    },
    Param {
        name: "Max bounces",
        min: 0.0,
        max: MAX_BOUNCES as f32,
        step: 1.0,
        precision: 0,
        get: |c| c.bounces as f32,
        set: |c, v| c.bounces = v.round() as u32,
    },
    Param {
        name: "Light speed",
        min: MIN_EMISSION_SPEED,
        max: MAX_EMISSION_SPEED,
        step: 0.01,
        precision: 2,
        get: |c| c.emission_speed,
        set: |c, v| c.emission_speed = v,
    },
    Param {
        name: "Pattern scale",
        min: MIN_EMISSION_SCALE,
        max: MAX_EMISSION_SCALE,
        step: 0.05,
        precision: 2,
        get: |c| c.emission_scale,
        set: |c, v| c.emission_scale = v,
    },
    Param {
        name: "Brightness",
        min: MIN_EMISSION_STRENGTH,
        max: MAX_EMISSION_STRENGTH,
        step: 0.05,
        precision: 2,
        get: |c| c.emission_strength,
        set: |c, v| c.emission_strength = v,
    },
];

fn spawn_panel(mut commands: Commands, cfg: Res<Config>) {
    let sliders = PARAMS
        .iter()
        .map(|p| param_slider(p, (p.get)(&cfg)))
        .collect::<Vec<_>>();
    commands.spawn_scene(bsn! {
        Node {
            position_type: PositionType::Absolute,
            left: px(12),
            top: px(PANEL_TOP),
            width: px(240),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            padding: UiRect::all(px(10)),
            border_radius: BorderRadius::all(px(6)),
        }
        ThemeBackgroundColor(tokens::WINDOW_BG)
        Children [
            {sliders}
        ]
    });
}

fn param_slider(p: &Param, value: f32) -> impl Scene + use<> {
    let (name, min, max, step, precision, set) = (p.name, p.min, p.max, p.step, p.precision, p.set);
    bsn! {
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(2),
        }
        Children [
            @label(name)
            --
            @FeathersSlider {
                @min: min,
                @max: max,
            }
            SliderValue(value)
            SliderStep(step)
            SliderPrecision(precision)
            on(move |change: On<ValueChange<f32>>, mut cfg: ResMut<Config>, mut commands: Commands| {
                commands.entity(change.source).insert(SliderValue(change.value));
                set(&mut cfg, change.value);
            })
        ]
    }
}
