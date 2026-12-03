//! A Feathers panel in the top left corner: the frame rate, and sliders for the
//! live-adjustable parameters in [`Config`].
//!
//! The sliders only write to [`Config`]; `apply_config` in `main.rs` carries the
//! changes over to the scene.

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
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

use crate::Config;

pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((FeathersPlugins, FrameTimeDiagnosticsPlugin::default()))
            .insert_resource(UiTheme(create_dark_theme()))
            .add_systems(Startup, spawn_panel)
            .add_systems(Update, update_fps_text);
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
        max: 64.0,
        step: 1.0,
        precision: 0,
        get: |c| c.bounces as f32,
        set: |c, v| c.bounces = v.round() as u32,
    },
    Param {
        name: "Edge thickness",
        min: 0.005,
        max: 0.2,
        step: 0.005,
        precision: 3,
        get: |c| c.edge_thickness,
        set: |c, v| c.edge_thickness = v,
    },
    Param {
        name: "Node radius",
        min: 0.02,
        max: 0.3,
        step: 0.01,
        precision: 2,
        get: |c| c.node_radius,
        set: |c, v| c.node_radius = v,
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
            top: px(12),
            width: px(240),
            flex_direction: FlexDirection::Column,
            row_gap: px(8),
            padding: UiRect::all(px(10)),
            border_radius: BorderRadius::all(px(6)),
        }
        ThemeBackgroundColor(tokens::WINDOW_BG)
        Children [
            @label("FPS: –") FpsText
            --
            {sliders}
        ]
    });
}

/// Marks the frame rate text.
#[derive(Component, Clone, Copy, Default)]
struct FpsText;

/// Refreshes the frame rate text a few times per second (every frame would be unreadable).
fn update_fps_text(
    diagnostics: Res<DiagnosticsStore>,
    time: Res<Time>,
    mut text: Query<&mut Text, With<FpsText>>,
    mut since_update: Local<f32>,
) {
    *since_update += time.delta_secs();
    if *since_update < 0.25 {
        return;
    }
    *since_update = 0.0;
    let Some(fps) = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
    else {
        return;
    };
    for mut t in &mut text {
        t.0 = format!("FPS: {fps:.0}");
    }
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
