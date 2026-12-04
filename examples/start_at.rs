//! Demonstrates `start_at` behavior across entities spawned before, midway toward,
//! and after the configured timestamp on the context clock.
use bevy::{color::palettes::css::*, prelude::*};
use bevy_ecs_animations::*;

const TARGET_START: f32 = 3.0;
const DURATION: f32 = 2.0;

fn main() -> AppExit {
    App::new()
        .add_plugins(DefaultPlugins)
        .register_animation::<CueBar>()
        .with_systems(Update, tick_cue_bar)
        .add_systems(Startup, startup)
        .add_systems(Update, (spawn_timed_bars, update_clock_hud))
        .add_observer(on_bar_finished)
        .run()
}

#[derive(Component)]
struct ClockHud;

#[derive(Component)]
struct RowsRoot;

#[derive(Component, Animation)]
#[animation(config = duration(DURATION).start_at(TARGET_START).remove_nothing())]
struct CueBar {
    title: &'static str,
    fill: Entity,
    status: Entity,
}

fn tick_cue_bar(
    bars: Query<(&CueBar, &Tick<CueBar>)>,
    mut nodes: Query<&mut Node>,
    mut texts: Query<&mut Text>,
) {
    for (bar, tick) in &bars {
        if let Ok(mut fill) = nodes.get_mut(bar.fill) {
            fill.width = percent(tick.normalized_t * 100.0);
        }
        if let Ok(mut status) = texts.get_mut(bar.status) {
            status.0 = format!(
                "{}  [running: t={:.2}s ({:.0}%)]",
                bar.title,
                tick.t,
                tick.normalized_t * 100.0
            );
        }
    }
}

fn on_bar_finished(
    finished: On<AnimationFinished<CueBar>>,
    bars: Query<&CueBar>,
    mut texts: Query<&mut Text>,
    time: Res<Time>,
) {
    let Ok(bar) = bars.get(finished.event_target()) else {
        return;
    };
    if let Ok(mut status) = texts.get_mut(bar.status) {
        status.0 = format!(
            "{}  [finished at clock={:.2}s]",
            bar.title,
            time.elapsed_secs()
        );
    }
}

fn spawn_bar_row(
    commands: &mut Commands,
    root: Entity,
    title: &'static str,
    initial_note: &str,
    color: Color,
) {
    let status = commands
        .spawn((
            Text::new(format!("{title}  [{initial_note}]")),
            TextFont {
                font_size: FontSize::Px(20.0),
                ..default()
            },
            TextColor::from(WHITE),
        ))
        .id();

    let fill = commands
        .spawn((
            Node {
                width: percent(0.0),
                height: percent(100.0),
                ..default()
            },
            BackgroundColor(color),
        ))
        .id();

    let track = commands
        .spawn((
            Node {
                width: percent(100.0),
                height: px(28.0),
                ..default()
            },
            BackgroundColor(Color::srgb(0.16, 0.16, 0.2)),
        ))
        .add_child(fill)
        .id();

    let row = commands
        .spawn((
            CueBar {
                title,
                fill,
                status,
            },
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(8.0),
                ..default()
            },
        ))
        .add_children(&[status, track])
        .id();

    commands.entity(root).add_child(row);
}

fn startup(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        Camera {
            clear_color: Color::BLACK.into(),
            ..default()
        },
    ));

    let clock_hud = commands
        .spawn((
            ClockHud,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(24.0),
                ..default()
            },
            TextColor::from(GOLD),
        ))
        .id();

    let rows_root = commands
        .spawn((
            RowsRoot,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(24.0),
                ..default()
            },
        ))
        .id();

    commands
        .spawn(Node {
            width: percent(100.0),
            height: percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            row_gap: px(32.0),
            padding: UiRect::horizontal(percent(10.0)),
            ..default()
        })
        .add_children(&[clock_hud, rows_root]);

    // 1. Spawned at t=0.0s, waiting for clock=3.0s
    spawn_bar_row(
        &mut commands,
        rows_root,
        "1. Spawned at 0.0s (start_at 3.0s)",
        "waiting for 3.00s",
        Color::from(DODGER_BLUE),
    );
}

fn spawn_timed_bars(
    mut stage: Local<u8>,
    time: Res<Time>,
    rows_root: Single<Entity, With<RowsRoot>>,
    mut commands: Commands,
) {
    let elapsed = time.elapsed_secs();

    // 2. Spawned midway at t=1.5s: still waits for 3.0s and runs in sync with #1
    if *stage == 0 && elapsed >= 1.5 {
        *stage = 1;
        spawn_bar_row(
            &mut commands,
            *rows_root,
            "2. Spawned at 1.5s (start_at 3.0s)",
            "waiting for 3.00s",
            Color::from(MEDIUM_SPRING_GREEN),
        );
    }

    // 3. Spawned late at t=4.0s: start_at(3.0s) is in the past, so it starts immediately at 0%
    if *stage == 1 && elapsed >= 4.0 {
        *stage = 2;
        spawn_bar_row(
            &mut commands,
            *rows_root,
            "3. Spawned at 4.0s (start_at 3.0s is in the past)",
            "starting immediately",
            Color::from(ORANGE_RED),
        );
    }
}

fn update_clock_hud(time: Res<Time>, mut hud: Single<&mut Text, With<ClockHud>>) {
    hud.0 = format!(
        "Clock: {:.2}s  |  Target start_at: {:.2}s  |  Duration: {:.2}s",
        time.elapsed_secs(),
        TARGET_START,
        DURATION
    );
}
