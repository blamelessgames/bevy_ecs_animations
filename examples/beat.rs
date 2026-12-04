//! Demonstrates `start_at` by synchronizing independently spawned animations
//! onto a shared beat on the context clock.
use std::f32::consts::TAU;

use bevy::{color::palettes::css::*, prelude::*, sprite_render::AlphaMode2d};
use bevy_ecs_animations::*;

const BEAT_INTERVAL: f64 = 2.0;

fn main() -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins)
        .register_animation::<Metronome>()
        .with_systems(Update, tick_metronome)
        .register_animation::<BeatPulse>()
        .with_systems(Update, tick_beat_pulse)
        .add_systems(Startup, startup)
        .add_systems(Update, (spawn_on_click, update_hud))
        .run()
}

#[derive(Resource)]
struct BeatAssets {
    dot: Handle<Mesh>,
}

#[derive(Component)]
struct HudText;

/// Continuous beat indicator running on the same clock period as `BEAT_INTERVAL`.
#[derive(Component, Animation)]
#[animation(config = duration_f64(BEAT_INTERVAL).repeat(u32::MAX))]
struct Metronome;

fn tick_metronome(
    mut rings: Query<(
        &mut Transform,
        &MeshMaterial2d<ColorMaterial>,
        &Tick<Metronome>,
    )>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    for (mut transform, material, tick) in &mut rings {
        // Shrink inward toward the beat so it's easy to anticipate the next pulse
        let scale = 1.6 - 1.1 * tick.normalized_t;
        transform.scale = Vec3::splat(scale);

        if let Some(mut material) = materials.get_mut(&material.0) {
            let alpha = 0.25 + 0.55 * tick.normalized_t;
            material.color.set_alpha(alpha);
        }
    }
}

/// An animation queued to start at an exact timestamp on `Time::elapsed()`.
/// Entities spawned at different moments in the same beat window share the same
/// `start_at` timestamp, so they wait quietly and burst in unison on the beat.
#[derive(Component, Animation)]
#[animation(config = duration(1.2).start_at_f64(self.0).despawn_entity())]
struct BeatPulse(f64);

fn tick_beat_pulse(
    mut pulses: Query<(
        &mut Transform,
        &MeshMaterial2d<ColorMaterial>,
        &Tick<BeatPulse>,
    )>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    for (mut transform, material, tick) in &mut pulses {
        let expand = EaseFunction::CubicOut.sample_unchecked(tick.normalized_t);
        let fade = EaseFunction::QuadraticIn.sample_unchecked(tick.normalized_t);

        transform.scale = Vec3::splat(0.25 + 2.0 * expand);
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.color.set_alpha(1.0 - fade);
        }
    }
}

fn next_beat(elapsed: f64) -> (u64, f64) {
    let beat_index = (elapsed / BEAT_INTERVAL).floor() as u64 + 1;
    (beat_index, beat_index as f64 * BEAT_INTERVAL)
}

fn beat_color(beat_index: u64) -> Color {
    Color::hsl((beat_index as f32 * 55.0) % 360.0, 0.85, 0.65)
}

fn spawn_pulse(
    commands: &mut Commands,
    assets: &BeatAssets,
    materials: &mut Assets<ColorMaterial>,
    pos: Vec2,
    beat_index: u64,
    start_at: f64,
) {
    commands.spawn((
        BeatPulse(start_at),
        Mesh2d(assets.dot.clone()),
        MeshMaterial2d(materials.add(ColorMaterial {
            color: beat_color(beat_index),
            alpha_mode: AlphaMode2d::Blend,
            ..default()
        })),
        Transform::from_translation(pos.extend(0.0)).with_scale(Vec3::splat(0.25)),
    ));
}

fn startup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn((
        Camera2d,
        Camera {
            clear_color: Color::BLACK.into(),
            ..default()
        },
    ));

    let dot = meshes.add(Circle::new(36.0));
    let assets = BeatAssets { dot };

    // Central metronome ring
    commands.spawn((
        Metronome,
        Mesh2d(meshes.add(Annulus::new(42.0, 48.0))),
        MeshMaterial2d(materials.add(ColorMaterial {
            color: Color::from(WHITE),
            alpha_mode: AlphaMode2d::Blend,
            ..default()
        })),
    ));

    // Seed an initial ring of pulses all targeting the first beat
    let (beat_index, first_beat) = next_beat(0.0);
    let count = 6;
    for i in 0..count {
        let angle = (i as f32 / count as f32) * TAU;
        let pos = Vec2::from_angle(angle) * 140.0;
        spawn_pulse(
            &mut commands,
            &assets,
            &mut materials,
            pos,
            beat_index,
            first_beat,
        );
    }

    commands.insert_resource(assets);

    // Simple HUD showing the shared clock and upcoming beat timestamp
    commands.spawn((
        HudText,
        Node {
            position_type: PositionType::Absolute,
            top: px(16.0),
            left: px(20.0),
            ..default()
        },
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(20.0),
            ..default()
        },
        TextColor::from(WHITE),
    ));
}

fn spawn_on_click(
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
    time: Res<Time>,
    assets: Res<BeatAssets>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut commands: Commands,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let (camera, camera_transform) = *camera;
    let Ok(world_pos) = camera.viewport_to_world_2d(camera_transform, cursor) else {
        return;
    };

    let (beat_index, target_time) = next_beat(time.elapsed_secs_f64());
    spawn_pulse(
        &mut commands,
        &assets,
        &mut materials,
        world_pos,
        beat_index,
        target_time,
    );
}

fn update_hud(time: Res<Time>, mut hud: Single<&mut Text, With<HudText>>) {
    let elapsed = time.elapsed_secs_f64();
    let (beat_index, target_time) = next_beat(elapsed);
    hud.0 = format!(
        "Click anywhere to queue a pulse for the next beat\nClock: {elapsed:.2}s  |  Beat #{beat_index} at {target_time:.2}s"
    );
}
