use core::{
    any::{TypeId, type_name},
    fmt::Debug,
    hash::Hash,
    marker::PhantomData,
    ops::{Deref, DerefMut},
    time::Duration,
};

use bevy_app::{App, Plugin, Update};
use bevy_ecs::{
    component::Component,
    entity::Entity,
    event::EntityEvent,
    lifecycle::{Insert, Remove},
    observer::On,
    query::Has,
    resource::Resource,
    schedule::{IntoScheduleConfigs, ScheduleConfigs, ScheduleLabel, SystemSet},
    system::{Commands, Query, Res, ScheduleSystem, SystemParam},
    world::{EntityWorldMut, World},
};
use bevy_platform::collections::HashSet;
use bevy_time::Time;

// bye bye, old
mod config;

#[cfg(test)]
mod test;

pub use config::*;

/// Core trait to define a [`Component`] as an animation, which associates it with a
/// timeline configured by the component instance.
///
/// Use it like
/// ```
/// use bevy::prelude::*;
/// use bevy_ecs_animations::*;
///
/// #[derive(Component, Default)]
/// struct Alpha(f32);
///
/// #[derive(Component)]
/// struct Fade;
///
/// fn tick_fade(mut fades: Query<(&Tick<Fade>, &mut Alpha)>) {
///     for (tick, mut alpha) in fades.iter_mut() {
///         alpha.0 = tick.normalized_t;
///     }
/// }
///
/// impl Animation for Fade {
///     fn configuration(&self) -> impl Into<AnimationConfiguration> {
///         2.5
///     }
/// }
///
/// fn setup(app: &mut App) {
///     app
///         .register_animation::<Fade>()
///         .with_systems(Update, tick_fade)
///         .add_systems(Startup, |mut commands: Commands| {
///             commands.spawn((Fade, Alpha::default()));
///         });
/// }
/// ```
///
/// Your tick system will run within the context of timeline management, which maintains
/// a per-animation-type `Tick` component on entities that have your animation inserted.
/// A `Tick` will be inserted on frames that occur while the timeline is active (started,
/// not paused, and not finished), and it will be removed on inactive frames (delayed,
/// paused, or finished).
///
/// You can do whatever Bevy supports in this system. You can update a single property
/// on a single entity or coordinate a series of separate animations on hundreds of
/// entities.
///
/// If you'd prefer to avoid insertion and removal costs for the `Tick` component, see
/// [`PersistentTick`].
///
/// The [`Animation`](derive@super::Animation) derive macro (or [`animation`](super::animation)
/// attribute macro) can automatically implement this trait for most cases.
pub trait Animation: Component + 'static {
    /// Optional default configuration for the animation's tick system when registered via
    /// [`add_animation`](AnimationAppExt::add_animation),
    /// [`add_animation_in_time_context`](AnimationAppExt::add_animation_in_time_context), or
    /// [`AnimationBuilder::with_default_system`].
    ///
    /// Defaults to a no-op system in [`Update`]. When using
    /// [`AnimationAppExt::register_animation`] with [`AnimationBuilder::with_systems`],
    /// this method is ignored and the systems passed to registration are used instead.
    ///
    /// Your system will be scheduled between this plugin's internal systems, one that prepares
    /// your tick and one that clean things up, and all systems will be added to a type-specific
    /// [`AnimationSystems`] [`SystemSet`] that is available for ordering relative to them.
    ///
    /// In a generic context the syntax is a little odd but bearable, you need to explicitly
    /// call [`into_configs`](bevy_ecs::schedule::IntoScheduleConfigs::into_configs) on your
    /// system
    /// ```ignore
    /// fn tick_system() { /* doing things */ }
    ///
    /// fn system() -> (impl ScheduleLabel, TickSystemConfigs) {
    ///     (Update, tick_system.into_configs())
    /// }
    /// ```
    ///
    /// You have fairly broad control over the schedule's ordering constraints
    /// ```ignore
    /// fn system() -> (impl ScheduleLabel, TickSystemConfigs) {
    ///     (
    ///         SomeCustomSchedule,
    ///         (
    ///             tick_system.after(some_other_system),
    ///             after_tick_system
    ///         ).chain()
    ///     )
    /// }
    /// ```
    ///
    /// However, run conditions attached directly to your tick system come with a caveat — they
    /// only apply to your system, while the internal timeline systems will still run. To gate
    /// the entire animation pipeline (tick preparation, your system, and cleanup) together, apply
    /// `.run_if(...)` to [`AnimationSystems`] via [`App::configure_sets`] instead. You can also
    /// control individual animations via [`AnimationController`] or
    /// [commands](AnimationCommandsExt), or pause a dedicated [`Time`] context via
    /// [`AnimationBuilder::in_time_context`].
    ///
    /// Note that [`TickSystemConfigs`] is just a nice type alias to make things
    /// readable, there's nothing special about a tick system as far as this crate is concerned
    fn system() -> (impl ScheduleLabel, TickSystemConfigs) {
        (Update, (|| {}).into_configs())
    }

    /// The configuration of the animation, minimally a duration.
    /// As [`AnimationConfiguration`] implements `From<f32>` you can just
    /// return that if it's all you need
    /// ```ignore
    /// fn configuration(&self) -> impl Into<AnimationConfiguration> {
    ///     2.0
    /// }
    /// ```
    ///
    /// This is invoked whenever an animation is inserted on an entity, and the returned
    /// state is used to configure that animation instance
    fn configuration(&self) -> impl Into<AnimationConfiguration>;
}

/// Information about the current state of an active [`Animation`], inserted as a component
/// on the same entity while the animation is active (i.e. started, not paused, not finished)
/// and removed from the entity when the animation is not active (i.e. delayed, paused, finished).
///
/// Query it in your system like
/// ```
/// use bevy::prelude::*;
/// use bevy_ecs_animations::*;
///
/// #[derive(Component)]
/// struct MyAnimation(f32);
///
/// fn ticking_away(mut targets: Query<&Tick<MyAnimation>>) {
///     // but with more interesting stuff
/// }
/// ```
///
/// See also [`PersistentTick`]
#[derive(Component)]
#[component(immutable)]
pub struct Tick<A> {
    /// current spot on the timeline, ranging from `start->start + duration`
    ///
    /// you will always receive a tick for the last frame of your timeline,
    /// i.e. animations always run to the very end
    pub t: f32,
    /// delta time from the previous frame to the current frame
    pub dt: f32,
    /// t, scaled to [0, 1]
    pub normalized_t: f32,
    /// current spot on the timeline as a [`Duration`]
    pub time: Duration,
    /// delta time from previous frame [`Duration`]
    pub delta: Duration,
    /// current repetitions, 1-based
    pub repetition: u32,
    finished: bool,
    _animation: PhantomData<fn() -> A>,
}

impl<A> Clone for Tick<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for Tick<A> {}

impl<A> Debug for Tick<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Tick")
            .field("t", &self.t)
            .field("dt", &self.dt)
            .field("normalized_t", &self.normalized_t)
            .field("repetition", &self.repetition)
            .finish()
    }
}

/// A [`Component`] wrapper for an optional [`Tick`], to signal that archetype
/// changes should be avoided.
///
/// `Tick`s are inserted and removed from their entities as a form of timeline
/// management, which is very convenient but does cause archetype changes.
///
/// To disable that behavior, make this a required component of your
/// [`Animation`] component and use it in your queries instead of `Tick`.
/// The value will be `None` on frames that are outside the timeline and `Some`
/// during frames that would normally have `Tick` inserted.
///
/// This also signals to the configuration that the default cleanup activity is
/// to do nothing, which can be overriden.
/// ```
/// use bevy::prelude::*;
/// use bevy_ecs_animations::*;
///
/// #[derive(Component)]
/// #[require(PersistentTick<MyAnimation>)]
/// struct MyAnimation;
///
/// // and the rest..
/// ```
#[derive(Component)]
#[component(immutable)]
pub struct PersistentTick<A>(Option<Tick<A>>);

impl<A> Default for PersistentTick<A> {
    fn default() -> Self {
        PersistentTick(None)
    }
}

impl<A> Clone for PersistentTick<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for PersistentTick<A> {}

impl<A> Deref for PersistentTick<A> {
    type Target = Option<Tick<A>>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<A> Debug for PersistentTick<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("PersistentTick").field(&self.0).finish()
    }
}

/// A nice alias
pub type TickSystemConfigs = ScheduleConfigs<ScheduleSystem>;

#[derive(Resource)]
struct AnimationRegistry(HashSet<TypeId>);

impl Default for AnimationRegistry {
    fn default() -> Self {
        AnimationRegistry(HashSet::with_capacity(16))
    }
}

/// Builder returned by [`AnimationAppExt::register_animation`] to configure and finalize
/// registration of an [`Animation`] component with an [`App`].
#[must_use = "animations do nothing unless finalized with `.with_systems(...)` or `.with_default_system()`"]
pub struct AnimationBuilder<'a, A, C = ()> {
    app: &'a mut App,
    _marker: PhantomData<fn() -> (A, C)>,
}

impl<'a, A: Animation, C: Default + Send + Sync + 'static> AnimationBuilder<'a, A, C> {
    /// Selects a non-default [`Time`] context `NewC` for this animation's timeline.
    pub fn in_time_context<NewC: Default + Send + Sync + 'static>(
        self,
    ) -> AnimationBuilder<'a, A, NewC> {
        AnimationBuilder {
            app: self.app,
            _marker: PhantomData,
        }
    }

    /// Finalizes registration in `schedule` with the provided tick `systems`.
    pub fn with_systems<M>(
        self,
        schedule: impl ScheduleLabel,
        systems: impl IntoScheduleConfigs<ScheduleSystem, M>,
    ) -> &'a mut App {
        register_animation_type::<A>(self.app);
        setup_animation::<A, C, M>(self.app, schedule, systems);
        self.app
    }

    /// Finalizes registration using [`Animation::system`].
    pub fn with_default_system(self) -> &'a mut App {
        let (schedule, system) = A::system();
        self.with_systems(schedule, system)
    }
}

/// Extends [`App`] with registration functions for [`Animation`]s, enabling the plugin
/// to maintain a timeline for the system(s) processing ticks
pub trait AnimationAppExt {
    /// Registers a [`Component`] that implements [`Animation`] with your app, using
    /// [`Animation::system`] and the default [`Time`] context.
    fn add_animation<A: Animation>(&mut self) -> &mut Self;

    /// Registers a [`Component`] that implements [`Animation`] with your app, using
    /// [`Animation::system`] and the supplied [`Time`] context.
    fn add_animation_in_time_context<A: Animation, C: Default + Send + Sync + 'static>(
        &mut self,
    ) -> &mut Self;

    /// Begins registering a [`Component`] that implements [`Animation`] with your app.
    /// Finish registration by calling [`AnimationBuilder::with_systems`] or
    /// [`AnimationBuilder::with_default_system`].
    ///
    /// ```
    /// use bevy::prelude::*;
    /// use bevy_ecs_animations::*;
    ///
    /// #[derive(Component, Animation)]
    /// #[animation(config = 1.0)]
    /// struct YourAnimation;
    ///
    /// fn tick_animation(_: Query<&Tick<YourAnimation>>) {
    ///     // animate something. anything. everything!
    /// }
    ///
    /// fn plugin(app: &mut App) {
    ///     // this makes the magic happen
    ///     app.register_animation::<YourAnimation>()
    ///         .with_systems(Update, tick_animation);
    /// }
    /// ```
    fn register_animation<A: Animation>(&mut self) -> AnimationBuilder<'_, A>;
}

fn register_animation_type<A: Animation>(app: &mut App) {
    if !app
        .world_mut()
        .get_resource_or_init::<AnimationRegistry>()
        .0
        .insert(TypeId::of::<A>())
    {
        panic!("Animation \"{}\" was already registered", type_name::<A>());
    }
}

fn setup_animation<A: Animation, C: Default + Send + Sync + 'static, M>(
    app: &mut App,
    schedule: impl ScheduleLabel,
    systems: impl IntoScheduleConfigs<ScheduleSystem, M>,
) {
    app.add_systems(
        schedule,
        (ticker::<A, C>, systems, post_tick::<A>)
            .chain()
            .in_set(AnimationSystems::<A>::default()),
    )
    .add_observer(on_insert::<A>)
    .add_observer(on_remove::<A>)
    .register_required_components::<A, InternalAnimationState<A>>();
}

impl AnimationAppExt for App {
    fn add_animation<A: Animation>(&mut self) -> &mut Self {
        self.add_animation_in_time_context::<A, ()>()
    }

    fn add_animation_in_time_context<A: Animation, C: Default + Send + Sync + 'static>(
        &mut self,
    ) -> &mut Self {
        register_animation_type::<A>(self);
        self.add_plugins(AnimationPlugin::<A, C>::default())
    }

    fn register_animation<A: Animation>(&mut self) -> AnimationBuilder<'_, A> {
        AnimationBuilder {
            app: self,
            _marker: PhantomData,
        }
    }
}

/// The [`SystemSet`] containing all the systems associated with an [`Animation`] type
/// (internal tick preparation, your tick system, and post-tick cleanup), exposed for
/// relative ordering and schedule-level run conditions.
///
/// Configuring a run condition on this set via [`App::configure_sets`] gates the entire
/// animation timeline rather than only your tick system:
/// ```
/// use bevy::prelude::*;
/// use bevy_ecs_animations::*;
///
/// #[derive(Component, Animation)]
/// #[animation(config = 1.0)]
/// struct MyAnimation;
///
/// fn tick_my_animation(_: Query<&Tick<MyAnimation>>) {}
///
/// fn should_animate() -> bool {
///     true
/// }
///
/// fn plugin(app: &mut App) {
///     app.register_animation::<MyAnimation>()
///         .with_systems(Update, tick_my_animation)
///         .configure_sets(
///             Update,
///             AnimationSystems::<MyAnimation>::default().run_if(should_animate),
///         );
/// }
/// ```
///
/// Note that gating this set freezes active timelines in place without removing any
/// currently active [`Tick`] components, and the underlying [`Time`] resource continues
/// advancing (which still affects timestamped [`start_at`](AnimationConfiguration::start_at)
/// starts). If you need clock time itself to pause, use
/// [`AnimationBuilder::in_time_context`] with a paused [`Time`] context instead.
/// with a paused [`Time`] context instead.
pub struct AnimationSystems<A: Animation>(PhantomData<fn() -> A>);

impl<A: Animation> SystemSet for AnimationSystems<A> {
    fn dyn_clone(&self) -> Box<dyn SystemSet> {
        Box::new(*self)
    }
}

impl<A: Animation> Debug for AnimationSystems<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", core::any::type_name::<AnimationSystems<A>>())
    }
}

impl<A: Animation> Default for AnimationSystems<A> {
    fn default() -> Self {
        AnimationSystems(PhantomData)
    }
}

impl<A: Animation> Clone for AnimationSystems<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A: Animation> PartialEq for AnimationSystems<A> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<A: Animation> Eq for AnimationSystems<A> {}

impl<A: Animation> Copy for AnimationSystems<A> {}

impl<A: Animation> Hash for AnimationSystems<A> {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        core::any::type_name::<AnimationSystems<A>>().hash(state);
    }
}

fn ticker<A: Animation, C: Default + Send + Sync + 'static>(
    mut animations: Query<(
        Entity,
        &mut InternalAnimationState<A>,
        Has<Tick<A>>,
        Has<PersistentTick<A>>,
    )>,
    mut commands: Commands,
    time: Res<Time<C>>,
) {
    let time = time.as_generic();
    for (entity, mut state, has_tick, has_persistent_tick) in animations.iter_mut() {
        if let Some(tick) = state.tick(&time) {
            if has_persistent_tick {
                commands.entity(entity).insert(PersistentTick(Some(tick)));
            } else {
                commands.entity(entity).insert(tick);
            }
            continue;
        };

        if has_tick {
            // this system can end up trying to remove this component from an animation in the same
            // frame as a despawn and the order is who knows what so we do this silently
            commands
                .entity(entity)
                .queue_silenced(|mut entity: EntityWorldMut| {
                    entity.remove::<Tick<A>>();
                });
        }

        if has_persistent_tick {
            commands.entity(entity).insert(PersistentTick::<A>(None));
        }
    }
}

fn post_tick<A: Animation>(
    mut animations: Query<(
        Entity,
        &mut InternalAnimationState<A>,
        Option<&Tick<A>>,
        Option<&PersistentTick<A>>,
    )>,
    mut commands: Commands,
) {
    for (entity, mut state, maybe_tick, maybe_persistent_tick) in animations.iter_mut() {
        let Some(tick) = maybe_tick
            .copied()
            .or(maybe_persistent_tick.and_then(|maybe| maybe.0))
        else {
            continue;
        };

        if tick.finished {
            state.repetition_finished();
        }

        if state.just_repeated() && state.configuration.events {
            commands.entity(entity).trigger(animation_repeated::<A>);
        }

        if state.finished() {
            if maybe_tick.is_some() {
                commands.entity(entity).remove::<Tick<A>>();
            }

            if state.configuration.events {
                commands.entity(entity).trigger(animation_finished::<A>);
            }
            // we aren't quiet about these moves because they're in the public API,
            // so we should warn on things going wrong since that's the user asking
            // for the wrong thing
            match state.configuration.removal {
                RemovalOptions::AnimationComponents => {
                    commands.entity(entity).remove::<(A, PersistentTick<A>)>();
                }
                RemovalOptions::Entity => {
                    commands.entity(entity).despawn();
                }
                // annoyingly can not combine this because guards apply to the whole arm?
                RemovalOptions::Default if maybe_tick.is_some() => {
                    commands.entity(entity).remove::<(A, Tick<A>)>();
                }
                RemovalOptions::Default | RemovalOptions::Nothing => { /* just so */ }
            }
        }
    }
}

#[derive(Copy, Clone)]
struct AnimationPlugin<A: Animation, C: Default + Send + Sync + 'static>(
    PhantomData<fn() -> A>,
    PhantomData<fn() -> C>,
);

impl<A: Animation, C: Default + Send + Sync + 'static> Default for AnimationPlugin<A, C> {
    fn default() -> Self {
        Self(PhantomData, PhantomData)
    }
}

impl<A: Animation, C: Default + Send + Sync + 'static> Plugin for AnimationPlugin<A, C> {
    fn build(&self, app: &mut App) {
        let (schedule, tick_system) = A::system();
        setup_animation::<A, C, _>(app, schedule, tick_system);
    }
}

fn on_insert<A: Animation>(
    add_animation: On<Insert<A>>,
    mut animations: Query<(&A, &mut InternalAnimationState<A>)>,
) {
    // this serves as the initialization phase
    let Ok((animation, mut state)) = animations.get_mut(add_animation.entity) else {
        return;
    };
    state.reset(animation.configuration().into());
}

fn on_remove<A: Animation>(state: On<Remove<A>>, mut commands: Commands) {
    commands
        .entity(state.entity)
        // silenced because if this was a despawn, bevy complains
        .queue_silenced(|mut entity: EntityWorldMut| {
            entity.remove::<(InternalAnimationState<A>, Tick<A>, PersistentTick<A>)>();
        });
}

/// Observe an entity to get notified when an animation finishes
#[derive(EntityEvent)]
pub struct AnimationFinished<A: Animation>(#[event_target] Entity, PhantomData<fn() -> A>);

impl<A: Animation> Debug for AnimationFinished<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("AnimationFinished").field(&self.0).finish()
    }
}

fn animation_finished<A: Animation>(entity: Entity) -> AnimationFinished<A> {
    AnimationFinished(entity, PhantomData)
}

/// Observe an entity to get notified when an animation repeats
#[derive(EntityEvent)]
pub struct AnimationRepeated<A: Animation>(#[event_target] Entity, PhantomData<fn() -> A>);

impl<A: Animation> Debug for AnimationRepeated<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("AnimationRepeated").field(&self.0).finish()
    }
}

fn animation_repeated<A: Animation>(entity: Entity) -> AnimationRepeated<A> {
    AnimationRepeated(entity, PhantomData)
}

/// The state of the animation. Users are free to inspect it!
#[derive(Debug, Clone, Copy)]
pub struct AnimationState {
    elapsed: Duration,
    repetitions_remaining: u32,
    finished: bool,
    paused: bool,
    configuration: ResolvedConfiguration,
}

impl Default for AnimationState {
    fn default() -> Self {
        Self {
            elapsed: Duration::ZERO,
            repetitions_remaining: 0,
            finished: false,
            paused: false,
            configuration: duration(0.0).resolve(),
        }
    }
}

impl AnimationState {
    fn repetition_finished(&mut self) -> bool {
        if self.repetitions_remaining <= 1 {
            self.repetitions_remaining = 0;
            self.finished = true;
            false
        } else {
            self.repetitions_remaining -= 1;
            self.elapsed = Duration::ZERO;
            true
        }
    }

    /// Wlapsed time of the animation. This always counts up even when the animation counts down.
    /// this is accumulated from the tick system's contextual [`Time`] resource
    pub const fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// The total repetitions the animation is configured to run
    pub const fn repetitions(&self) -> u32 {
        self.configuration.repetitions
    }

    /// the repetitions this animation has remaining
    pub const fn repetitions_remaining(&self) -> u32 {
        self.repetitions_remaining
    }

    /// the current repetition being animated
    pub const fn repetition(&self) -> u32 {
        (self.configuration.repetitions - self.repetitions_remaining) + 1
    }

    /// whether the animation is finished
    pub const fn finished(&self) -> bool {
        self.finished
    }

    /// whether the animation is paused
    pub const fn paused(&self) -> bool {
        self.paused
    }
}

/// what we do in the shadows
#[derive(Component, Clone, Copy)]
struct InternalAnimationState<A> {
    /// the public part of the state
    state: AnimationState,
    /// the real elapsed timer outside delays
    total_elapsed: Duration,
    /// if the animation just repeated
    just_repeated: bool,
    /// saving divisions in every frame
    inv_duration: f64,
    _animation: PhantomData<fn() -> A>,
}

impl<A> Deref for InternalAnimationState<A> {
    type Target = AnimationState;

    fn deref(&self) -> &Self::Target {
        &self.state
    }
}

impl<A> DerefMut for InternalAnimationState<A> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.state
    }
}

impl<A> Default for InternalAnimationState<A> {
    fn default() -> Self {
        InternalAnimationState {
            state: Default::default(),
            total_elapsed: Duration::ZERO,
            just_repeated: false,
            inv_duration: 0.0,
            _animation: PhantomData,
        }
    }
}

impl<A> From<&InternalAnimationState<A>> for AnimationState {
    fn from(value: &InternalAnimationState<A>) -> Self {
        value.state
    }
}

impl<A> InternalAnimationState<A> {
    fn repetition_finished(&mut self) {
        if self.state.repetition_finished() {
            self.just_repeated = true;
        }
    }

    fn finished(&self) -> bool {
        self.state.finished
    }

    fn just_repeated(&mut self) -> bool {
        let just_repeated = self.just_repeated;
        self.just_repeated = false;
        just_repeated
    }

    fn reset(&mut self, configuration: AnimationConfiguration) {
        let configuration = configuration.resolve();
        self.total_elapsed = Duration::ZERO;
        self.just_repeated = false;
        self.state = AnimationState {
            elapsed: Duration::ZERO,
            //last_dt: 0.0,
            repetitions_remaining: configuration.repetitions,
            finished: configuration.repetitions == 0,
            paused: configuration.paused,
            configuration,
        };
        // duration is always finite and non-negative so this is safe
        self.inv_duration = if configuration.duration.is_zero() {
            0.0
        } else {
            configuration.duration.as_secs_f64().recip()
        };
    }

    fn finish(&mut self) {
        if self.state.finished {
            return;
        }
        self.state.paused = false;
        self.state.configuration.start = ResolvedStart::Immediately;
        self.state.elapsed = self
            .state
            .configuration
            .start_after
            .saturating_add(self.state.configuration.duration);
        self.state.repetitions_remaining = 1;
    }
}

impl<A: Animation> InternalAnimationState<A> {
    fn tick(&mut self, time: &Time) -> Option<Tick<A>> {
        let delta_in = time.delta();
        // paused and finished animations do nothing, zero-delta frames do nothing
        if self.state.paused || self.state.finished || delta_in <= Duration::ZERO {
            return None;
        }

        let delta = match self.configuration.start {
            ResolvedStart::Immediately => delta_in,
            ResolvedStart::At(start_at) => {
                let elapsed = time.elapsed();
                if start_at >= elapsed {
                    return None;
                }
                delta_in.min(elapsed - start_at)
            }
            ResolvedStart::WithDelay(delay) => {
                // first, treat delay as being entirely outside the timeline
                // return until we've sunk it all, be sure to account for leftover dt
                // this behavior may become configurable
                let in_delay = self.total_elapsed < delay;
                self.total_elapsed = self.total_elapsed.saturating_add(delta_in);

                if in_delay && self.total_elapsed <= delay {
                    return None;
                } else if in_delay {
                    self.total_elapsed - delay
                } else {
                    delta_in
                }
            }
        };

        // now we get to  ask configuration for what really happened!
        let Some(AnimationTickState {
            time,
            delta,
            finished,
        }) = self.state.configuration.t(self.state.elapsed, delta)
        else {
            // if None, we're outside the ticking range, just accumulate
            // self.state.last_dt = dt;
            self.state.elapsed = self.state.elapsed.saturating_add(delta);
            return None;
        };
        // otherwise accumulate what might be trimmed
        // self.state.last_dt = dt;
        self.state.elapsed = self.state.elapsed.saturating_add(delta);
        let t = time.as_secs_f32();
        let dt = delta.as_secs_f32();
        let normalized_t = if self.configuration.duration.is_zero() {
            match self.configuration.mode {
                PlaybackMode::Forward => 1.0,
                PlaybackMode::Reverse => 0.0,
            }
        } else {
            (time
                .saturating_sub(self.configuration.start_after)
                .as_secs_f64()
                * self.inv_duration) as f32
        };

        Some(Tick {
            t,
            dt,
            normalized_t,
            time,
            delta,
            repetition: self.state.repetition(),
            finished,
            _animation: PhantomData,
        })
    }
}

struct AnimationTickState {
    time: Duration,
    delta: Duration,
    finished: bool,
}

/// Control and query [`Animation`]s of a given type
#[derive(SystemParam)]
pub struct AnimationController<'w, 's, A: Animation> {
    animations: Query<'w, 's, (&'static A, &'static mut InternalAnimationState<A>)>,
}

impl<'w, 's, A: Animation> AnimationController<'w, 's, A> {
    /// Reset the specified animation, which will re-read the configuration
    pub fn reset(&mut self, entity: Entity) -> &mut Self {
        if let Ok((animation, mut state)) = self.animations.get_mut(entity) {
            state.reset(animation.configuration().into());
        }
        self
    }

    /// Reset all animations of this type, which will re-read all configurations
    pub fn reset_all(&mut self) -> &mut Self {
        for (animation, mut state) in self.animations.iter_mut() {
            state.reset(animation.configuration().into());
        }
        self
    }

    /// Cause the specified animation to finish
    /// This is subject to tick system timing glitches, so might not land on exactly the last frame
    pub fn finish(&mut self, entity: Entity) -> &mut Self {
        if let Ok((_, mut state)) = self.animations.get_mut(entity) {
            state.finish();
        }
        self
    }

    /// Cause all animations of this type to finish
    /// This is subject to tick system timing glitches, so might not land on exactly the last frame
    pub fn finish_all(&mut self) -> &mut Self {
        for (_, mut state) in self.animations.iter_mut() {
            state.finish();
        }
        self
    }
}

impl<'w, 's, A: Animation> AnimationController<'w, 's, A> {
    /// Query the finished state of the specified animation, if present
    pub fn finished(&self, entity: Entity) -> Option<bool> {
        self.animations
            .get(entity)
            .ok()
            .map(|(_, state)| state.finished)
    }

    /// Query if all animations of this type are finished. Will return `true` if
    /// there are no animations
    pub fn all_finished(&self) -> bool {
        self.animations.iter().all(|(_, state)| state.finished)
    }

    /// Retrieve a copy of the state of the specified animation, if present
    pub fn state(&self, entity: Entity) -> Option<AnimationState> {
        self.animations
            .get(entity)
            .ok()
            .map(|(_, state)| state.state)
    }

    /// Retrieve copies of the states of all animations of this type
    pub fn states(&self) -> Vec<AnimationState> {
        self.animations
            .iter()
            .map(|(_, state)| state.state)
            .collect()
    }

    /// Flip the `paused` state of the specified animation
    pub fn flip_pause(&mut self, entity: Entity) -> &mut Self {
        if let Ok((_, mut state)) = self.animations.get_mut(entity) {
            state.paused = !state.paused;
        }
        self
    }

    /// Pause the specified animation
    pub fn pause(&mut self, entity: Entity) -> &mut Self {
        if let Ok((_, mut state)) = self.animations.get_mut(entity) {
            state.paused = true;
        }
        self
    }

    /// Unpause the specified animation
    pub fn unpause(&mut self, entity: Entity) -> &mut Self {
        if let Ok((_, mut state)) = self.animations.get_mut(entity) {
            state.paused = false;
        }
        self
    }

    /// Flip the `paused` state of all animations of this type
    pub fn flip_pause_all(&mut self) -> &mut Self {
        for (_, mut state) in self.animations.iter_mut() {
            state.paused = !state.paused;
        }
        self
    }

    /// Pause all animations of this type
    pub fn pause_all(&mut self) -> &mut Self {
        for (_, mut state) in self.animations.iter_mut() {
            state.paused = true;
        }
        self
    }

    /// Unpause all animations of this type
    pub fn unpause_all(&mut self) -> &mut Self {
        for (_, mut state) in self.animations.iter_mut() {
            state.paused = false;
        }
        self
    }
}

/// Command interface to control animations commands-style. if you want to make immediate
/// changes or query internal state live, use [`AnimationController`] as a system parameter
pub trait AnimationCommandsExt {
    /// Reset the tick state of the identified entity for the specified animation type
    fn reset<A: Animation>(&mut self, entity: Entity) -> &mut Self;

    /// Reset the tick states of all animations of the specified type
    fn reset_all<A: Animation>(&mut self) -> &mut Self;

    /// Pushes the tick state of the idenfitied entity of the specified type to the last frame
    /// of the last repetition.
    ///
    /// This is subject to tick system timing glitches, so might not land on exactly the last frame
    fn finish<A: Animation>(&mut self, entity: Entity) -> &mut Self;

    /// Pushes the tick state of all animations of the specified type to the last frame of the
    /// last repetition.
    ///
    /// This is subject to tick system timing glitches, so might not land on exactly the last frame
    fn finish_all<A: Animation>(&mut self) -> &mut Self;

    /// Flip the pause state of the identified entity for the specified animation type
    fn flip_pause<A: Animation>(&mut self, entity: Entity) -> &mut Self;

    /// Pause the identified entity for the specified animation type
    fn pause<A: Animation>(&mut self, entity: Entity) -> &mut Self;

    /// Unpause the identified entity for the specified animation type
    fn unpause<A: Animation>(&mut self, entity: Entity) -> &mut Self;

    /// Flip the pause states of all animations of the specified type
    fn flip_pause_all<A: Animation>(&mut self) -> &mut Self;

    /// Pause all animations of the specified type
    fn pause_all<A: Animation>(&mut self) -> &mut Self;

    /// Unpause all animations of the specified type
    fn unpause_all<A: Animation>(&mut self) -> &mut Self;
}

impl AnimationCommandsExt for Commands<'_, '_> {
    fn reset<A: Animation>(&mut self, entity: Entity) -> &mut Self {
        self.queue(move |world: &mut World| {
            let mut query = world.query::<(&mut InternalAnimationState<A>, &A)>();
            let Ok((mut state, animation)) = query.get_mut(world, entity) else {
                return;
            };
            state.reset(animation.configuration().into());
        });
        self
    }

    fn reset_all<A: Animation>(&mut self) -> &mut Self {
        self.queue(|world: &mut World| {
            let mut query = world.query::<(&mut InternalAnimationState<A>, &A)>();
            for (mut state, animation) in query.iter_mut(world) {
                state.reset(animation.configuration().into());
            }
        });
        self
    }

    fn finish<A: Animation>(&mut self, entity: Entity) -> &mut Self {
        self.queue(move |world: &mut World| {
            let mut query = world.query::<&mut InternalAnimationState<A>>();
            let Ok(mut state) = query.get_mut(world, entity) else {
                return;
            };
            state.finish();
        });
        self
    }

    fn finish_all<A: Animation>(&mut self) -> &mut Self {
        self.queue(|world: &mut World| {
            let mut query = world.query::<&mut InternalAnimationState<A>>();
            for mut state in query.iter_mut(world) {
                state.finish();
            }
        });
        self
    }

    fn flip_pause<A: Animation>(&mut self, entity: Entity) -> &mut Self {
        self.queue(move |world: &mut World| {
            if let Some(mut state) = world.get_mut::<InternalAnimationState<A>>(entity) {
                state.paused = !state.paused;
            }
        });
        self
    }

    fn pause<A: Animation>(&mut self, entity: Entity) -> &mut Self {
        self.queue(move |world: &mut World| {
            if let Some(mut state) = world.get_mut::<InternalAnimationState<A>>(entity) {
                state.paused = true;
            }
        });
        self
    }

    fn unpause<A: Animation>(&mut self, entity: Entity) -> &mut Self {
        self.queue(move |world: &mut World| {
            if let Some(mut state) = world.get_mut::<InternalAnimationState<A>>(entity) {
                state.paused = false;
            }
        });
        self
    }

    fn flip_pause_all<A: Animation>(&mut self) -> &mut Self {
        self.queue(move |world: &mut World| {
            let mut query = world.query::<&mut InternalAnimationState<A>>();
            for mut state in query.iter_mut(world) {
                state.paused = !state.paused;
            }
        });
        self
    }

    fn pause_all<A: Animation>(&mut self) -> &mut Self {
        self.queue(move |world: &mut World| {
            let mut query = world.query::<&mut InternalAnimationState<A>>();
            for mut state in query.iter_mut(world) {
                state.paused = true;
            }
        });
        self
    }

    fn unpause_all<A: Animation>(&mut self) -> &mut Self {
        self.queue(move |world: &mut World| {
            let mut query = world.query::<&mut InternalAnimationState<A>>();
            for mut state in query.iter_mut(world) {
                state.paused = false;
            }
        });
        self
    }
}
