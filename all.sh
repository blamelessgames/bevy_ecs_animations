#!/usr/bin/env sh

set -e

cargo fmt --all -- --check

cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo build --workspace --all-targets --all-features
cargo test --workspace --all-targets --all-features
cargo test --doc --all-features

# Feature matrix for the library crate (examples and doctests require default features)
for flags in \
    "--no-default-features" \
    "--no-default-features --features std" \
    "--no-default-features --features macros" \
    "--no-default-features --features combinators,std" \
    "--no-default-features --features combinators,libm" \
    "--no-default-features --features combinators,nostd-libm" \
    "--no-default-features --features combinators,macros,libm" \
    ""
do
    echo "=== checking feature flags: ${flags:-default} ==="
    # shellcheck disable=SC2086
    cargo clippy --lib $flags -- -D warnings
    # shellcheck disable=SC2086
    cargo test --lib $flags
done
