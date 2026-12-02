use core::time::Duration;

use crate::core::AnimationTickState;

/// Encapsulates the configuration for an animation. Construct using the [From]
/// implementation for f32, which supplies the duration, the minimal requirement.
///
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0); // 4 seconds. must not be negative!
/// ```
///
/// Most of this is directed toward configuring a timeline for the animation.
/// The simplest case is just supplying a duration. Your animation will run from `0.0->duration`,
/// your tick system will get t values over that range, then the plugin will
/// trigger a finished event, remove the animation (and associated state) from the entity, and that's that.
///
/// You can do a lot more.
///
/// The animation usually starts when the timeline starts, at 0.0 seconds. You can set a different
/// start time on the timeline if you need one via [`start_after`](Self::start_after). The system
/// will begin receiving ticks when the timeline reaches this point, and it will continue ticking
/// for `duration` seconds, so your tick system will receive t values running from `start->duration + start`
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).start_after(2.0);
/// ```
/// You can also delay the timeline. The delay counts down before the timeline starts. Nothing about your ticks
/// changes, except the plugin doesn't start your timeline for `delay` seconds.
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).delay_by(2.0);
/// ```
/// Alternatively, you can schedule the timeline to start at a specific elapsed timestamp on the
/// animation's context clock (mutually exclusive with [`delay_by`](Self::delay_by) and
/// [`start_immediately`](Self::start_immediately)).
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).start_at(2.0);
/// ```
/// So by default, the timeline starts immediately, sending ticks to your tick system,
/// and it gets t values running from `0.0->duration`, and you can move this around.
///
/// So far the animation has always run forward, but you can also run in reverse.
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).play_in_reverse();
/// ```
/// This bears some explanation. Your tick method will now receive t values in reverse order,
/// but everything else proceeds forward (time's arrow is uncompromising on this). What this means is first,
/// any configured wait (`delay_by` or `start_at`) expires, then the timeline ticks silently for `start_after`
/// seconds, then your tick method will be invoked, receiving t values from `start_after + duration->start_after`.
///
/// By default, animations have 1 repetition, but you can ask for more.
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).repeat(2); // or more!
/// ```
/// This is pretty straightforward - after the delay expires, the timeline is run for as many repetitions as you configure
///
/// You can also set a count of 0, which means the animation will not play until you intervene somehow. However, if you simply
/// want to start the animation paused, you can configure that.
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).start_paused(true);
/// ```
/// In this case, you'll have to use a [command](super::AnimationCommandsExt) or [`AnimationController`](super::AnimationController)
/// to unpause it before anything animates.
///
/// You can also configure how the plugin behaves when an animation finishes, which means that the animation has
/// run through its entire timeline as many times as it has been configured to repeat. By default, the plugin will trigger
/// [`AnimationRepeated`](super::AnimationRepeated) when an animation finishes a repetition, and [`AnimationFinished`](super::AnimationFinished)
/// when the overall animation is finished. You can disable this, if you don't care about the events (or maybe have so many
/// animations running the overhead matters).
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).trigger_events(false);
/// ```
///
/// The plugin will also do a little cleanup for you. By default, the animation component and associated state components will be
/// removed from the entity on finish. This causes an archetype move and also means you cannot reset the animation or read the
/// state. If you prefer, you can have the plugin do nothing, which means it can be restarted via
/// [commands](super::AnimationCommandsExt) or an [`AnimationController`](super::AnimationController).
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).remove_nothing();
/// ```
///
/// You can also have the plugin despawn the containing entity
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).despawn_entity();
/// ```
///
/// Or if you want the default back, it's here
/// ```
/// # use bevy_ecs_animations::AnimationConfiguration;
/// AnimationConfiguration::from(4.0).remove_animation();
/// ```
///
/// That's it so far!
#[must_use]
#[derive(Debug, Copy, Clone)]
pub struct AnimationConfiguration {
    /// total duration of the animation in seconds, starts ticking after delay
    duration: TimeValue,
    /// animation start behavior
    start: Start,
    /// seconds to tick off the timeline before starting the animation
    start_after: TimeValue,
    /// set forward or reverse
    mode: PlaybackMode,
    /// total number of times to run the animation. delay
    repetitions: u32,
    /// set to start the animation in the paused state
    paused: bool,
    /// whether to trigger events
    events: bool,
    /// behavior for cleanup
    removal: RemovalOptions,
}

impl From<f32> for AnimationConfiguration {
    fn from(duration: f32) -> Self {
        Self::duration(duration)
    }
}

/// An AnimationConfiguration that runs for 3,600 seconds
/// with 4.3ish billion repetitions
#[inline]
pub const fn forever() -> AnimationConfiguration {
    AnimationConfiguration::forever()
}

/// Common case helper because writing `AnimationConfiguration::duration()`
/// gets old and (10.0).into() feels off
#[inline]
pub const fn duration(duration: f32) -> AnimationConfiguration {
    AnimationConfiguration::duration(duration)
}

/// Common case helper because writing `AnimationConfiguration::duration()`
/// gets old and (10.0).into() feels off
#[inline]
pub const fn duration_f64(duration: f64) -> AnimationConfiguration {
    AnimationConfiguration::duration_f64(duration)
}

/// Common case helper because writing `AnimationConfiguration::duration()`
/// gets old and (10.0).into() feels off
#[inline]
pub const fn duration_time(duration: Duration) -> AnimationConfiguration {
    AnimationConfiguration::duration_time(duration)
}

impl AnimationConfiguration {
    /// One hour, repeated 4,294,967,295 times
    ///
    /// *technically nowhere near forever
    #[inline]
    pub const fn forever() -> Self {
        Self::duration_time(Duration::from_secs(3600)).repeat(u32::MAX)
    }

    /// Create a new configuration with a duration.
    ///
    /// Panics if duration is not finite and positive.
    #[inline]
    pub const fn duration(duration: f32) -> Self {
        assert!(
            duration.is_finite() && duration >= 0.0,
            "Duration must be finite and cannot be negative"
        );
        Self {
            duration: TimeValue::F32(duration),
            start: Start::Immediately,
            start_after: TimeValue::Duration(Duration::ZERO),
            mode: PlaybackMode::Forward,
            repetitions: 1,
            paused: false,
            events: true,
            removal: RemovalOptions::Default,
        }
    }
    /// Create a new configuration with a duration.
    ///
    /// Panics if duration is not finite and positive.
    #[inline]
    pub const fn duration_f64(duration: f64) -> Self {
        assert!(
            duration.is_finite() && duration >= 0.0,
            "Duration must be finite and cannot be negative"
        );
        Self {
            duration: TimeValue::F64(duration),
            start: Start::Immediately,
            start_after: TimeValue::Duration(Duration::ZERO),
            mode: PlaybackMode::Forward,
            repetitions: 1,
            paused: false,
            events: true,
            removal: RemovalOptions::Default,
        }
    }

    /// Create a new configuration with a duration.
    pub const fn duration_time(duration: Duration) -> Self {
        Self {
            duration: TimeValue::Duration(duration),
            start: Start::Immediately,
            start_after: TimeValue::Duration(Duration::ZERO),
            mode: PlaybackMode::Forward,
            repetitions: 1,
            paused: false,
            events: true,
            removal: RemovalOptions::Default,
        }
    }

    /// Configure the animation to start immediately. This is the default. This is mutually exclusive
    /// with delayed starts and configured timestamp starts.
    #[inline]
    pub const fn start_immediately(mut self) -> Self {
        self.start = Start::Immediately;
        self
    }

    /// Set a timestamp for animation start, using the animation's context clock. If this is in the past,
    /// the animation will start immediately. This is mutually exclusive with delayed starts and explicit
    /// immediate starts.
    ///
    /// Must be finite and cannot be negative.
    #[inline]
    pub const fn start_at(mut self, start: f32) -> Self {
        assert!(
            start.is_finite() && start >= 0.0,
            "Start must be finite and cannot be negative"
        );
        self.start = Start::At(TimeValue::F32(start));
        self
    }

    /// Set a timestamp for animation start, using the animation's context clock. If this is in the past,
    /// the animation will start immediately. This is mutually exclusive with delayed starts and explicit
    /// immediate starts.
    ///
    /// Must be finite and cannot be negative.
    #[inline]
    pub const fn start_at_f64(mut self, start: f64) -> Self {
        assert!(
            start.is_finite() && start >= 0.0,
            "Start must be finite and cannot be negative"
        );
        self.start = Start::At(TimeValue::F64(start));
        self
    }

    /// Set a timestamp for animation start, using the animation's context clock. If this is in the past,
    /// the animation will start immediately. This is mutually exclusive with delayed starts and explicit
    /// immediate starts.
    #[inline]
    pub const fn start_at_time(mut self, start: Duration) -> Self {
        self.start = Start::At(TimeValue::Duration(start));
        self
    }

    /// Seconds to "tick off" the timeline before it officially starts. This is mutually exclusive with
    /// explicit immediate starts and timestamped starts.
    ///
    /// Must be finite and cannot be negative.
    #[inline]
    pub const fn delay_by(mut self, delay: f32) -> Self {
        assert!(
            delay.is_finite() && delay >= 0.0,
            "Delay must be finite and cannot be negative"
        );
        self.start = Start::WithDelay(TimeValue::F32(delay));
        self
    }

    /// Seconds to "tick off" the timeline before it officially starts. This is mutually exclusive with
    /// explicit immediate starts and timestamped starts.
    ///
    /// Must be finite and cannot be negative.
    #[inline]
    pub const fn delay_by_f64(mut self, delay: f64) -> Self {
        assert!(
            delay.is_finite() && delay >= 0.0,
            "Delay must be finite and cannot be negative"
        );
        self.start = Start::WithDelay(TimeValue::F64(delay));
        self
    }

    /// Seconds to "tick off" the timeline before it officially starts. This is mutually exclusive with
    /// explicit immediate starts and timestamped starts.
    #[inline]
    pub const fn delay_by_time(mut self, delay: Duration) -> Self {
        self.start = Start::WithDelay(TimeValue::Duration(delay));
        self
    }

    /// Set a start point on the animation's timeline when this animation begins ticking, in seconds. In effect,
    /// this sets the initial time value of [`Tick`](super::Tick)s, without impacting overall duration.
    ///
    /// Defaults to 0.0
    ///
    /// Must be finite and cannot be negative.
    #[inline]
    pub const fn start_after(mut self, start_after: f32) -> Self {
        assert!(
            start_after.is_finite() && start_after >= 0.0,
            "Start must be finite and cannot be negative"
        );
        self.start_after = TimeValue::F32(start_after);
        self
    }

    /// Set a start point on the animation's timeline when this animation begins ticking, in seconds.  In effect,
    /// this sets the initial time value of [`Tick`](super::Tick)s, without impacting overall duration.
    ///
    /// Defaults to 0.0
    ///
    /// Must be finite and cannot be negative.
    #[inline]
    pub const fn start_after_f64(mut self, start_after: f64) -> Self {
        assert!(
            start_after.is_finite() && start_after >= 0.0,
            "Start must be finite and cannot be negative"
        );
        self.start_after = TimeValue::F64(start_after);
        self
    }

    /// Set a start point on the animation's timeline when this animation begins ticking, in seconds.  In effect,
    /// this sets the initial time value of [`Tick`](super::Tick)s, without impacting overall duration.
    ///
    /// Defaults to 0.0
    #[inline]
    pub const fn start_after_time(mut self, start_after: Duration) -> Self {
        self.start_after = TimeValue::Duration(start_after);
        self
    }

    /// Play the animation in forward order
    ///
    /// This is the default
    #[inline]
    pub const fn play_forward(mut self) -> Self {
        self.mode = PlaybackMode::Forward;
        self
    }

    /// Play the animation in reverse
    #[inline]
    pub const fn play_in_reverse(mut self) -> Self {
        self.mode = PlaybackMode::Reverse;
        self
    }

    /// set repetition count. 0 is valid but results in an animation that finishes
    /// immediately
    #[inline]
    pub const fn repeat(mut self, repetitions: u32) -> Self {
        self.repetitions = repetitions;
        self
    }

    /// pass `true` to pause at start, doing nothing until you intervene
    ///
    /// default is `false`
    #[inline]
    pub const fn start_paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// pass `false` to disable triggering documented events
    ///
    /// default is `true`
    #[inline]
    pub const fn trigger_events(mut self, events: bool) -> Self {
        self.events = events;
        self
    }

    /// When the animation is finished, remove the component + internal state from the entity
    ///
    /// this is the default.
    #[inline]
    pub const fn remove_animation(mut self) -> Self {
        self.removal = RemovalOptions::AnimationComponents;
        self
    }

    /// When the animation is finished, despawn the entity
    #[inline]
    pub const fn despawn_entity(mut self) -> Self {
        self.removal = RemovalOptions::Entity;
        self
    }

    /// When the animation is finished, leave everything sitting there. Animations can be
    /// restarted with [commands](super::AnimationCommandsExt) or an
    /// [`AnimationController`](super::AnimationController)
    #[inline]
    pub const fn remove_nothing(mut self) -> Self {
        self.removal = RemovalOptions::Nothing;
        self
    }

    pub(super) fn resolve(&self) -> ResolvedConfiguration {
        ResolvedConfiguration {
            start: self.start.resolve(),
            start_after: self.start_after.resolve(),
            duration: self.duration.resolve(),
            mode: self.mode,
            repetitions: self.repetitions,
            paused: self.paused,
            events: self.events,
            removal: self.removal,
        }
    }
}

#[derive(Debug, Copy, Clone)]
enum TimeValue {
    F32(f32),
    F64(f64),
    Duration(Duration),
}

impl TimeValue {
    fn resolve(&self) -> Duration {
        match *self {
            TimeValue::F32(secs) => Duration::try_from_secs_f32(secs).unwrap_or(Duration::MAX),
            TimeValue::F64(secs) => Duration::try_from_secs_f64(secs).unwrap_or(Duration::MAX),
            TimeValue::Duration(duration) => duration,
        }
    }
}

#[derive(Debug, Copy, Clone)]
enum Start {
    Immediately,
    At(TimeValue),
    WithDelay(TimeValue),
}

impl Start {
    fn resolve(&self) -> ResolvedStart {
        match *self {
            Start::Immediately => ResolvedStart::Immediately,
            Start::At(time) => ResolvedStart::At(time.resolve()),
            Start::WithDelay(time) => ResolvedStart::WithDelay(time.resolve()),
        }
    }
}

#[derive(Debug, Copy, Clone)]
pub(super) enum ResolvedStart {
    Immediately,
    At(Duration),
    WithDelay(Duration),
}

#[derive(Debug, Copy, Clone)]
pub(super) enum PlaybackMode {
    Forward,
    Reverse,
}

#[derive(Debug, Copy, Clone)]
pub(super) enum RemovalOptions {
    /// in default this depends on whether the user enabled persistent ticks
    Default,
    /// remove animation component + associated components from the entity default for normal ticks
    AnimationComponents,
    /// despawn the entity
    Entity,
    /// do nothing, default for persistent ticks
    Nothing,
}

#[derive(Debug, Copy, Clone)]
pub(super) struct ResolvedConfiguration {
    /// start up behavior
    pub(super) start: ResolvedStart,
    /// time to tick off the timeline before starting the animation
    pub(super) start_after: Duration,
    /// total duration of the animation, starts ticking after delay
    pub(super) duration: Duration,
    /// set forward or reverse
    pub(super) mode: PlaybackMode,
    /// total number of times to run the animation. delay
    pub(super) repetitions: u32,
    /// set to start the animation in the paused state
    pub(super) paused: bool,
    /// whether to trigger events
    pub(super) events: bool,
    /// behavior for cleanup
    pub(super) removal: RemovalOptions,
}

impl ResolvedConfiguration {
    /// handles the logic of turning last frame's elapsed time + this frame's dt into t and dt values
    /// for the animation's tick method, and also determines if it finished, or if there's no reason
    /// to tick
    pub(super) fn t(&self, elapsed: Duration, dt: Duration) -> Option<AnimationTickState> {
        let end = self.start_after.saturating_add(self.duration);
        let now = elapsed.saturating_add(dt);

        // if it's over, say so
        if now >= end {
            let produced_end = match self.mode {
                PlaybackMode::Forward => end,
                PlaybackMode::Reverse => self.start_after,
            };
            // adjust the dt
            Some(AnimationTickState {
                time: produced_end,
                delta: end.saturating_sub(elapsed),
                finished: true,
            })
        // if its still before the start, say so
        } else if now < self.start_after {
            None
        // otherwise everything is great!
        } else {
            let produced_now = match self.mode {
                PlaybackMode::Forward => now,
                PlaybackMode::Reverse => self.start_after.saturating_add(end - now),
            };
            Some(AnimationTickState {
                time: produced_now,
                delta: dt,
                finished: false,
            })
        }
    }
}
