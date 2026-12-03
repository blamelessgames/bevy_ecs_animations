# bevy_ecs_animations
A plugin focused on timeline management for procedural animations

## Workflow: Plan Before Editing

Before making any file edits or running state-changing commands for a task:
1. **Inspect first:** Read the relevant files and verify existing patterns, APIs, and constraints (read-only).
2. **Align before acting:** Inline in chat—without waiting for an explicit `/plan` command—cover:
   - **Clarifying questions** for any ambiguities, edge cases, or unstated preferences.
   - **Options & tradeoffs** when there is more than one reasonable approach.
   - **Plan overview** summarizing the files/components to touch, the intended behavior, and how it will be verified.
3. **Wait for approval:** Do not modify files or run mutating commands until the user approves the plan (or explicitly tells you to skip planning and proceed).

Once a plan is approved, carry out all the edits needed to complete it without asking for per-edit confirmation—unless you hit an unexpected blocker or scope change that invalidates the agreed plan.

## Testing Philosophy

- **Default to integration tests:** Verify coarse, observable behavior by running real components together. Avoid mocking internal modules unless hitting an external network/service boundary.
- **Reserve unit tests for pure logic:** Write isolated unit tests only for pure functions, state transformations, or algorithms with tricky edge cases.
- **Test behavior, not implementation:** Assert on outputs and state changes, not internal method calls. Keep test suites lean and high-signal.

## Ecosystem Guidelines

- **Bevy 0.20:** This workspace tracks recent Bevy releases (currently `0.20`). Do not assume older Bevy (0.14–0.18) APIs—when uncertain about a type, trait, or schedule API, verify against `Cargo.lock` and crate sources rather than guessing.