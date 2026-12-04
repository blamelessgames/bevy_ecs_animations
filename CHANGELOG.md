# Changes

### 0.20.4
- new derive macro and registration style, to be somewhat more idiomatically "bevy"
- deprecated existing registration API
- made event construction public, for tests
- lots of quality stuff
    - fix timeline edge cases, finish() state handling, and AnimationRepeated events
    - fix #[animation] macro path resolution, generics, and tick type extraction
    - add #[must_use] on AnimationConfiguration, Debug impls, and feature matrix checks

### 0.20.3
- configure animations to start at a particular elapsed time on the context clock using `start_at`
- fix a bug where inactive animations could cause active animations to skip ticks

### 0.20.2
The time and precision release!
- added a registration variant to specify the `Time` context used by an animation type. You can run your animation on whichever clock you desire, regardless of the default context of the schedule
- reworked ticking machinery to use `Duration` and added configuration and reporting support, for high-precision use. This does mean that you may notice small (generally sub-millisecond) discrepancies in certain outputs from prior versions
- cleaned up use of `std` in favor of `core`
- made the macros crate an optional, default feature. if you are both `no-default-features` and using the macro, you'll need to add the `macros` feature
- added release machinery for lowered update cycle friction so i don't have to work much to keep this up to date with bevy

### 0.20.1
This release includes a few new features to enhance the functionality and ease the use of the crate, as well as some general improvements to the code and documentation
- new attribute macro to define the `Animation` implementation
- `PersistentTick`, to avoid archetype changes if desired
- Added a per-animation type `SystemSet` (`AnimationSystems`), exposed for ordering
- some internal improvements to ticking
- doc fixes
- updated MSRV to 1.97.1, missed from the bevy update

### 0.20.0
- updated to bevy 0.20
- removed deprecated code
- new "cascade" example, thanks @bokubeam!

### 0.19.2
- deprecated the existing API and made it much simpler and amenable to a derive macro

### 0.19.1
- Fixed the way t values are calculated, in my zeal to release I skipped test cases that later occurred to me, which let a dumb bug through where dt wasn't accumulated til the next frame

### 0.19.0 
- initial release