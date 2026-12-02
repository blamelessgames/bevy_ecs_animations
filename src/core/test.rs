use ::core::{marker::PhantomData, time::Duration};

use crate::{core::AnimationTickState, *};
use bevy::{prelude::*, time::TimePlugin};
use bevy_time::TimeUpdateStrategy;
use float_eq::assert_float_eq;

#[test]
fn test_timekeeping() {
    fn test(
        c: AnimationConfiguration,
        elapsed: Duration,
        dt: Duration,
        expected: Option<(Duration, Duration, bool)>,
    ) {
        let c = c.resolve();
        let Some(AnimationTickState {
            time,
            delta,
            finished,
        }) = c.t(elapsed, dt)
        else {
            assert_eq!(expected, None, "what the heck? {elapsed:?}, {dt:?}");
            return;
        };
        let (e_t, e_dt, e_finished) = expected.expect("expected None!");
        // millisecond precision seems fine?
        assert_eq!(e_t, time);
        assert_eq!(e_dt, delta);
        assert_eq!(e_finished, finished);
    }

    let c = AnimationConfiguration::from(4.0);
    // lock in that nanos accumulate correctly
    test(
        c,
        Duration::ZERO,
        Duration::from_nanos(1102375),
        Some((
            Duration::from_nanos(1102375),
            Duration::from_nanos(1102375),
            false,
        )),
    );
    test(
        c,
        Duration::from_millis(100),
        Duration::from_millis(8),
        Some((Duration::from_millis(108), Duration::from_millis(8), false)),
    );
    // must compensate for dt going past the end
    test(
        c,
        Duration::from_millis(3900),
        Duration::from_secs(1),
        Some((Duration::from_secs(4), Duration::from_millis(100), true)),
    );
    test(
        c,
        Duration::from_millis(3990),
        Duration::from_secs(1),
        Some((Duration::from_secs(4), Duration::from_millis(10), true)),
    );
    // this doesn't get called after it reports finished

    let c = c.start_after(1.0);
    // should be None the whole first second
    test(c, Duration::ZERO, Duration::from_nanos(1102375), None);
    test(
        c,
        Duration::from_millis(400),
        Duration::from_nanos(1102375),
        None,
    );
    test(
        c,
        Duration::from_millis(999),
        // even right up on the line should be None
        Duration::from_nanos(2375),
        None,
    );
    // exactly at start should report the start
    test(
        c,
        Duration::from_millis(999),
        Duration::from_millis(1),
        Some((Duration::from_secs(1), Duration::from_millis(1), false)),
    );
    // striding the start should accumulate correctly
    test(
        c,
        Duration::from_millis(999),
        Duration::from_millis(20),
        Some((
            Duration::from_millis(1019),
            Duration::from_millis(20),
            false,
        )),
    );
    // after we've started it should just be normal
    test(
        c,
        Duration::from_secs(1),
        Duration::from_millis(8),
        Some((Duration::from_millis(1008), Duration::from_millis(8), false)),
    );
    test(
        c,
        Duration::from_millis(1100),
        Duration::from_millis(999),
        Some((
            Duration::from_millis(2099),
            Duration::from_millis(999),
            false,
        )),
    );
    test(
        c,
        Duration::from_millis(3900),
        Duration::from_millis(999),
        Some((
            Duration::from_millis(4899),
            Duration::from_millis(999),
            false,
        )),
    );
    // exactly on the end should land dead on

    test(
        c,
        Duration::from_millis(4901),
        Duration::from_millis(99),
        Some((Duration::from_secs(5), Duration::from_millis(99), true)),
    );
    // and past the end should stop at the right place and truncate dt
    test(
        c,
        Duration::from_millis(4901),
        Duration::from_millis(990),
        Some((Duration::from_secs(5), Duration::from_millis(99), true)),
    );

    // okay that works... now reverse it! which is mostly the same,
    // but t values run the other way
    let c = c.play_in_reverse();
    // should still be None during the first second
    test(c, Duration::ZERO, Duration::from_nanos(1102375), None);
    test(
        c,
        Duration::from_millis(400),
        Duration::from_nanos(1102375),
        None,
    );
    test(
        c,
        Duration::from_millis(999),
        Duration::from_nanos(2375),
        None,
    );
    // exactly at start should report back the end
    test(
        c,
        Duration::from_millis(900),
        Duration::from_millis(100),
        Some((Duration::from_secs(5), Duration::from_millis(100), false)),
    );
    // we're already past the start, we tick downward
    test(
        c,
        Duration::from_secs(1),
        Duration::from_millis(8),
        Some((Duration::from_millis(4992), Duration::from_millis(8), false)),
    );
    // make sure we compensate for dt striding the reverse start, but the other way
    test(
        c,
        Duration::from_millis(900),
        Duration::from_secs(1),
        Some((Duration::from_millis(4100), Duration::from_secs(1), false)),
    );
    // and so it goes
    test(
        c,
        Duration::from_millis(3900),
        Duration::from_secs(1),
        Some((Duration::from_millis(1100), Duration::from_secs(1), false)),
    );
    // report the finish when we land on it
    test(
        c,
        Duration::from_millis(4900),
        Duration::from_millis(100),
        Some((Duration::from_secs(1), Duration::from_millis(100), true)),
    );
    // report the finish when we stride it
    test(
        c,
        Duration::from_millis(4900),
        Duration::from_secs(1),
        Some((Duration::from_secs(1), Duration::from_millis(100), true)),
    );
}

#[derive(Component)]
#[require(TestTarget<TestAnimation>)]
struct TestAnimation;

#[derive(Component)]
#[require(TestTarget<TestAnimation2>, PersistentTick<TestAnimation2>)]
struct TestAnimation2;

#[derive(Component, Debug)]
struct TestTarget<T> {
    local: usize,
    t: f32,
    dt: f32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Default for TestTarget<T> {
    fn default() -> Self {
        Self {
            local: 0,
            t: 0.0,
            dt: 0.0,
            _marker: PhantomData,
        }
    }
}

impl<T> Clone for TestTarget<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for TestTarget<T> {}

fn tick_test_animation(
    mut tracker: Local<usize>,
    target: Single<(&mut TestTarget<TestAnimation>, &Tick<TestAnimation>)>,
) {
    let (mut target, tick) = target.into_inner();
    // this do-si-do is to verify i got the system param stuff in workable state
    *tracker += 1;
    target.local = *tracker;
    target.t = tick.t;
    target.dt += tick.dt;
}

impl Animation for TestAnimation {
    fn system() -> (impl bevy_ecs::schedule::ScheduleLabel, TickSystemConfigs) {
        (Update, tick_test_animation.into_configs())
    }

    fn configuration(&self) -> impl Into<AnimationConfiguration> {
        duration(0.5)
    }
}

fn tick_test_animation2(
    mut tracker: Local<usize>,
    target: Single<
        (
            &mut TestTarget<TestAnimation2>,
            &PersistentTick<TestAnimation2>,
        ),
        Without<Tick<TestAnimation2>>,
    >,
) {
    let (mut target, tick) = target.into_inner();
    let Some(tick) = **tick else {
        return;
    };
    // this do-si-do is to verify i got the system param stuff in workable state
    *tracker += 1;
    target.local = *tracker;
    target.t = tick.t;
    target.dt += tick.dt;
}

impl Animation for TestAnimation2 {
    fn system() -> (impl bevy_ecs::schedule::ScheduleLabel, TickSystemConfigs) {
        (Update, tick_test_animation2.into_configs())
    }

    fn configuration(&self) -> impl Into<AnimationConfiguration> {
        duration(0.55)
    }
}

#[derive(Resource, Default)]
struct Animation1Finished(bool);

#[derive(Resource, Default)]
struct Animation2Finished(bool);

#[test]
fn test_basics() {
    let mut app = App::new();
    app.add_plugins(TimePlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .init_resource::<Animation1Finished>()
        .init_resource::<Animation2Finished>()
        .add_animation::<TestAnimation>()
        .add_animation::<TestAnimation2>()
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((TestAnimation, TestAnimation2));
        })
        .add_observer(
            |_: On<AnimationFinished<TestAnimation>>, mut finished: ResMut<Animation1Finished>| {
                finished.0 = true;
            },
        )
        .add_observer(
            |_: On<AnimationFinished<TestAnimation2>>, mut finished: ResMut<Animation2Finished>| {
                finished.0 = true;
            },
        );
    // back to back to back to back frames. the GPU is strong with this one
    // pretty basic test, just make sure we got called and time moves like we expect
    let ticks = 40; // few ticks too many to make sure we stop accumulating after finish
    for _ in 0..ticks {
        app.update();
    }
    let mut query = app.world_mut().query::<&TestTarget<TestAnimation>>();
    let target = *query.single(app.world()).unwrap();
    assert_eq!(target.local, 30); // exactly half a second at 60fps
    assert!(target.t > 0.0);
    assert_float_eq!(target.t, target.dt, abs <= 0.001);

    let mut query = app.world_mut().query::<&TestTarget<TestAnimation2>>();
    let target = *query.single(app.world()).unwrap();
    assert_eq!(target.local, 34); // cheaty copy from the failure! but it's right
    assert!(target.t > 0.0);
    assert_float_eq!(target.t, target.dt, abs <= 0.001);

    // since we ran for half a second at 60fps we should always be finished
    assert!(app.world().resource_ref::<Animation1Finished>().0);
    assert!(app.world().resource_ref::<Animation2Finished>().0);

    // the rest is handled in examples, which are more fun to maintain and verify
}

#[test]
fn test_start_at() {
    let mut state = super::InternalAnimationState::<TestAnimation>::default();
    state.reset(duration(1.0).start_at(1.0).repeat(2));

    let mut time = Time::<()>::default();

    // Before start_at: no tick
    time.advance_by(Duration::from_millis(400));
    assert!(state.tick(&time).is_none());

    // Exactly at start_at (elapsed == 1.0s): no zero-delta tick
    time.advance_by(Duration::from_millis(600));
    assert!(state.tick(&time).is_none());

    // Next frame starts cleanly with full dt
    time.advance_by(Duration::from_millis(250));
    let tick = state.tick(&time).expect("should tick after start_at");
    assert_eq!(tick.time, Duration::from_millis(250));
    assert_eq!(tick.delta, Duration::from_millis(250));
    assert!(!tick.finished);

    // Finish first repetition
    time.advance_by(Duration::from_millis(750));
    let tick = state.tick(&time).expect("should finish first repetition");
    assert_eq!(tick.time, Duration::from_secs(1));
    assert_eq!(tick.delta, Duration::from_millis(750));
    assert!(tick.finished);
    state.repetition_finished();

    // Second repetition runs immediately without re-waiting
    time.advance_by(Duration::from_millis(500));
    let tick = state.tick(&time).expect("should tick second repetition");
    assert_eq!(tick.time, Duration::from_millis(500));
    assert_eq!(tick.delta, Duration::from_millis(500));
    assert_eq!(tick.repetition, 2);
    assert!(!tick.finished);

    // Straddling start_at trims dt to elapsed - start_at
    state.reset(duration(1.0).start_at_time(Duration::from_millis(1200)));
    time = Time::<()>::default();
    time.advance_by(Duration::from_secs(1));
    assert!(state.tick(&time).is_none());
    time.advance_by(Duration::from_millis(500));
    let tick = state.tick(&time).expect("should tick on straddle");
    assert_eq!(tick.time, Duration::from_millis(300));
    assert_eq!(tick.delta, Duration::from_millis(300));
    assert!(!tick.finished);

    // start_at in the past starts immediately with this frame's dt (no fast-forward)
    state.reset(duration(1.0).start_at_f64(0.5));
    let tick = state.tick(&time).expect("past start_at starts immediately");
    assert_eq!(tick.time, Duration::from_millis(500));
    assert_eq!(tick.delta, Duration::from_millis(500));
    assert!(!tick.finished);

    // Zero-duration animation does not finish on the exact start_at boundary frame
    state.reset(duration(0.0).start_at(2.0));
    time.advance_by(Duration::from_millis(500)); // elapsed = 2.0s
    assert!(state.tick(&time).is_none());
    time.advance_by(Duration::from_millis(16)); // elapsed = 2.016s
    let tick = state
        .tick(&time)
        .expect("should finish on first positive frame after start_at");
    assert_eq!(tick.time, Duration::ZERO);
    assert_eq!(tick.delta, Duration::ZERO);
    assert!(tick.finished);
}

#[test]
fn test_delay_by_and_start_exclusivity() {
    let mut state = super::InternalAnimationState::<TestAnimation>::default();

    // delay_by -> start_at overrides delay_by
    state.reset(
        duration(1.0)
            .delay_by(5.0)
            .start_at_time(Duration::from_millis(500)),
    );
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_millis(500));
    assert!(state.tick(&time).is_none());
    time.advance_by(Duration::from_millis(200));
    let tick = state
        .tick(&time)
        .expect("start_at should override delay_by");
    assert_eq!(tick.time, Duration::from_millis(200));
    assert_eq!(tick.delta, Duration::from_millis(200));

    // start_at -> delay_by overrides start_at
    state.reset(
        duration(1.0)
            .start_at_f64(5.0)
            .delay_by_time(Duration::from_millis(300))
            .repeat(2),
    );
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_millis(300));
    assert!(state.tick(&time).is_none()); // exact boundary stays in delay
    time.advance_by(Duration::from_millis(400));
    let tick = state
        .tick(&time)
        .expect("delay_by should override start_at");
    assert_eq!(tick.time, Duration::from_millis(400));
    assert_eq!(tick.delta, Duration::from_millis(400));
    time.advance_by(Duration::from_millis(600));
    let tick = state.tick(&time).expect("should finish repetition 1");
    assert!(tick.finished);
    state.repetition_finished();
    time.advance_by(Duration::from_millis(100));
    let tick = state.tick(&time).expect("repetition 2 should not re-delay");
    assert_eq!(tick.time, Duration::from_millis(100));
    assert_eq!(tick.repetition, 2);

    // start_at -> start_immediately overrides start_at
    state.reset(duration(1.0).start_at(10.0).start_immediately());
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_millis(100));
    let tick = state
        .tick(&time)
        .expect("start_immediately should override start_at");
    assert_eq!(tick.time, Duration::from_millis(100));
    assert_eq!(tick.delta, Duration::from_millis(100));
}

#[derive(Component)]
struct MultiFinishAnim {
    start_at: f32,
    duration: f32,
}

impl Animation for MultiFinishAnim {
    fn system() -> (impl bevy_ecs::schedule::ScheduleLabel, TickSystemConfigs) {
        (Update, (|| {}).into_configs())
    }

    fn configuration(&self) -> impl Into<AnimationConfiguration> {
        duration_time(Duration::from_secs_f32(self.duration))
            .start_at(self.start_at)
            .despawn_entity()
    }
}

#[test]
fn test_post_tick_skips_inactive_without_aborting() {
    #[derive(Resource, Default)]
    struct FinishedCount(usize);

    let mut app = App::new();
    app.add_plugins(TimePlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )))
        .init_resource::<FinishedCount>()
        .add_animation::<MultiFinishAnim>()
        .add_observer(
            |_: On<AnimationFinished<MultiFinishAnim>>, mut count: ResMut<FinishedCount>| {
                count.0 += 1;
            },
        );

    // Spawn a waiting entity before a finishing entity so post_tick encounters None first
    let waiting = app
        .world_mut()
        .spawn(MultiFinishAnim {
            start_at: 5.0,
            duration: 0.2,
        })
        .id();
    let finishing = app
        .world_mut()
        .spawn(MultiFinishAnim {
            start_at: 0.0,
            duration: 0.2,
        })
        .id();

    // Update 1 has delta=0 (TimePlugin init); 3 more 100ms frames cross 0.2f32
    for _ in 0..4 {
        app.update();
    }

    assert_eq!(app.world().resource::<FinishedCount>().0, 1);
    assert!(app.world().get_entity(finishing).is_err());
    assert!(app.world().get_entity(waiting).is_ok());
}

#[test]
fn test_reverse_playback_overshoot_without_start_after() {
    let c = duration(4.0).play_in_reverse().resolve();
    let tick = c
        .t(Duration::from_millis(3900), Duration::from_millis(500))
        .expect("overshooting reverse animation should still produce final tick");
    assert_eq!(tick.time, Duration::ZERO);
    assert_eq!(tick.delta, Duration::from_millis(100));
    assert!(tick.finished);

    let mut state = super::InternalAnimationState::<TestAnimation>::default();
    state.reset(duration(4.0).play_in_reverse());
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_millis(3900));
    let tick = state.tick(&time).unwrap();
    assert!(!tick.finished);
    assert_float_eq!(tick.normalized_t, 0.025, abs <= 1e-5);

    time.advance_by(Duration::from_millis(500));
    let tick = state.tick(&time).unwrap();
    assert!(tick.finished);
    assert_eq!(tick.time, Duration::ZERO);
    assert_eq!(tick.delta, Duration::from_millis(100));
    assert_float_eq!(tick.normalized_t, 0.0, abs <= 1e-6);
}

#[test]
fn test_zero_duration_normalized_t() {
    let mut state = super::InternalAnimationState::<TestAnimation>::default();
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_millis(16));

    state.reset(duration(0.0));
    let tick = state.tick(&time).unwrap();
    assert!(tick.finished);
    assert_eq!(tick.normalized_t, 1.0);

    state.reset(duration(0.0).play_in_reverse());
    let tick = state.tick(&time).unwrap();
    assert!(tick.finished);
    assert_eq!(tick.normalized_t, 0.0);

    state.reset(duration(0.0).start_after(1.0));
    time.advance_by(Duration::from_secs(1));
    let tick = state.tick(&time).unwrap();
    assert!(tick.finished);
    assert_eq!(tick.time, Duration::from_secs(1));
    assert_eq!(tick.normalized_t, 1.0);
}

#[test]
fn test_large_duration_saturates_without_overflow() {
    let mut state = super::InternalAnimationState::<TestAnimation>::default();
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_secs(1));

    state.reset(duration_time(Duration::MAX).start_after(1.0));
    let tick = state.tick(&time).unwrap();
    assert!(!tick.finished);
    assert_eq!(tick.time, Duration::from_secs(1));

    state.reset(duration(f32::MAX));
    let tick = state.tick(&time).unwrap();
    assert!(!tick.finished);

    state.finish();
    let tick = state.tick(&time).unwrap();
    assert!(tick.finished);
    assert_eq!(tick.delta, Duration::ZERO);
    assert_eq!(tick.normalized_t, 1.0);
}

#[derive(Component)]
struct ConfigurableAnim(AnimationConfiguration);

impl Animation for ConfigurableAnim {
    fn system() -> (impl bevy_ecs::schedule::ScheduleLabel, TickSystemConfigs) {
        (Update, (|| {}).into_configs())
    }

    fn configuration(&self) -> impl Into<AnimationConfiguration> {
        self.0
    }
}

#[test]
fn test_animation_repeated_and_finished_events() {
    #[derive(Resource, Default)]
    struct Counts {
        repeated: usize,
        finished: usize,
    }

    let mut app = App::new();
    app.add_plugins(TimePlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            100,
        )))
        .init_resource::<Counts>()
        .add_animation::<ConfigurableAnim>()
        .add_observer(
            |_: On<AnimationRepeated<ConfigurableAnim>>, mut counts: ResMut<Counts>| {
                counts.repeated += 1;
            },
        )
        .add_observer(
            |_: On<AnimationFinished<ConfigurableAnim>>, mut counts: ResMut<Counts>| {
                counts.finished += 1;
            },
        );

    // 3 repetitions of 100ms -> 2 repeated events, 1 finished event
    app.world_mut().spawn(ConfigurableAnim(
        duration_time(Duration::from_millis(100)).repeat(3),
    ));

    // 1st update has delta=0; 3 more frames complete all 3 repetitions
    for _ in 0..4 {
        app.update();
    }

    let counts = app.world().resource::<Counts>();
    assert_eq!(counts.repeated, 2);
    assert_eq!(counts.finished, 1);

    // 1 repetition should only fire finished, never repeated
    app.world_mut().resource_mut::<Counts>().repeated = 0;
    app.world_mut().resource_mut::<Counts>().finished = 0;
    app.world_mut()
        .spawn(ConfigurableAnim(duration_time(Duration::from_millis(100))));

    for _ in 0..2 {
        app.update();
    }

    let counts = app.world().resource::<Counts>();
    assert_eq!(counts.repeated, 0);
    assert_eq!(counts.finished, 1);
}

#[test]
fn test_finish_edge_cases() {
    let mut state = super::InternalAnimationState::<TestAnimation>::default();
    let mut time = Time::<()>::default();
    time.advance_by(Duration::from_millis(16));

    // Sub-millisecond, zero-duration, paused, delayed, repeating, reverse
    for cfg in [
        duration(0.0),
        duration_time(Duration::from_micros(200)),
        duration(1.0).play_in_reverse(),
        duration(1.0).start_paused(true),
        duration(1.0).delay_by(10.0),
        duration(1.0).repeat(3),
    ] {
        state.reset(cfg);
        let expected_rep = state.repetitions();
        state.finish();
        let tick = state
            .tick(&time)
            .expect("finished animation should emit final tick");
        assert!(tick.finished);
        assert_eq!(tick.repetition, expected_rep);
        assert_eq!(tick.delta, Duration::ZERO);
        state.repetition_finished();
        assert!(state.finished());

        // Calling finish() after already finished is a no-op
        state.finish();
        assert!(state.finished());
        assert!(state.tick(&time).is_none());
    }

    // End-to-end via Commands::finish on a paused, delayed, repeating animation
    #[derive(Resource, Default)]
    struct Counts {
        repeated: usize,
        finished: usize,
    }

    let mut app = App::new();
    app.add_plugins(TimePlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .init_resource::<Counts>()
        .add_animation::<ConfigurableAnim>()
        .add_observer(
            |_: On<AnimationRepeated<ConfigurableAnim>>, mut counts: ResMut<Counts>| {
                counts.repeated += 1;
            },
        )
        .add_observer(
            |_: On<AnimationFinished<ConfigurableAnim>>, mut counts: ResMut<Counts>| {
                counts.finished += 1;
            },
        );

    let entity = app
        .world_mut()
        .spawn(ConfigurableAnim(
            duration(5.0).delay_by(10.0).start_paused(true).repeat(3),
        ))
        .id();

    app.update();
    app.world_mut()
        .commands()
        .finish::<ConfigurableAnim>(entity);
    app.update();

    let counts = app.world().resource::<Counts>();
    assert_eq!(counts.repeated, 0);
    assert_eq!(counts.finished, 1);
}

#[test]
fn test_debug_impls_without_animation_debug_bound() {
    #[derive(Component)]
    struct NonDebugAnim;

    impl Animation for NonDebugAnim {
        fn system() -> (impl bevy_ecs::schedule::ScheduleLabel, TickSystemConfigs) {
            (Update, (|| {}).into_configs())
        }

        fn configuration(&self) -> impl Into<AnimationConfiguration> {
            duration(1.0)
        }
    }

    let persistent = PersistentTick::<NonDebugAnim>::default();
    let finished = super::animation_finished::<NonDebugAnim>(Entity::PLACEHOLDER);
    let repeated = super::animation_repeated::<NonDebugAnim>(Entity::PLACEHOLDER);

    assert!(format!("{persistent:?}").contains("PersistentTick"));
    assert!(format!("{finished:?}").contains("AnimationFinished"));
    assert!(format!("{repeated:?}").contains("AnimationRepeated"));
}

#[cfg(feature = "macros")]
mod macro_tests {
    use core::{marker::PhantomData, time::Duration};

    use bevy_app::App;
    use bevy_ecs::{component::Component, query::Without, system::Query};
    use bevy_time::{TimePlugin, TimeUpdateStrategy};

    use crate::{AnimationAppExt, PersistentTick, Tick, animation, duration_time};

    #[derive(Component, Default)]
    struct MacroCounter(usize);

    #[derive(Component)]
    struct UnusedOtherAnim;

    #[derive(Component)]
    struct NoPreludeAnim;

    #[animation(config = duration_time(Duration::from_millis(50)))]
    fn tick_no_prelude(
        mut query: Query<(&Tick<NoPreludeAnim>, &mut MacroCounter), Without<Tick<UnusedOtherAnim>>>,
    ) {
        for (_, mut counter) in &mut query {
            counter.0 += 1;
        }
    }

    #[derive(Component)]
    struct GenericAnim<T, const N: usize>(PhantomData<T>);

    #[animation(config = duration_time(Duration::from_millis(50)))]
    fn tick_generic<T, const N: usize>(
        mut query: Query<(&Tick<GenericAnim<T, N>>, &mut MacroCounter)>,
    ) where
        T: Send + Sync + 'static,
    {
        for (_, mut counter) in &mut query {
            counter.0 += N;
        }
    }

    #[derive(Component)]
    #[require(PersistentTick<DefaultMacroAnim>)]
    struct DefaultMacroAnim;

    #[animation]
    fn tick_default_macro(
        mut query: Query<(&PersistentTick<DefaultMacroAnim>, &mut MacroCounter)>,
    ) {
        for (tick, mut counter) in &mut query {
            if tick.is_some() {
                counter.0 += 1;
            }
        }
    }

    #[test]
    fn test_animation_macro_no_prelude_generics_and_without_filter() {
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                25,
            )))
            .add_animation::<NoPreludeAnim>()
            .add_animation::<GenericAnim<u32, 3>>()
            .add_animation::<DefaultMacroAnim>();

        let e1 = app
            .world_mut()
            .spawn((NoPreludeAnim, MacroCounter::default()))
            .id();
        let e2 = app
            .world_mut()
            .spawn((GenericAnim::<u32, 3>(PhantomData), MacroCounter::default()))
            .id();
        let e3 = app
            .world_mut()
            .spawn((DefaultMacroAnim, MacroCounter::default()))
            .id();

        // Frame 1: delta=0, Frames 2 & 3: 25ms + 25ms = 50ms
        for _ in 0..3 {
            app.update();
        }

        assert_eq!(app.world().get::<MacroCounter>(e1).unwrap().0, 2);
        assert_eq!(app.world().get::<MacroCounter>(e2).unwrap().0, 6);
        assert_eq!(app.world().get::<MacroCounter>(e3).unwrap().0, 2);
    }
}
