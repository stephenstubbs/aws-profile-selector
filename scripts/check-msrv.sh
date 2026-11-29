#!/bin/sh
# Proves the declared MSRV instead of assuming the host toolchain.
set -eu
cd "$(dirname "$0")/.."

declared=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
channel=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
case "$channel" in
    "$declared" | "$declared".*) ;;
    *)
        printf 'MSRV mismatch: Cargo.toml declares %s, rust-toolchain.toml selects %s\n' \
            "$declared" "$channel" >&2
        exit 1
        ;;
esac

if ! command -v rustup >/dev/null 2>&1; then
    printf '%s\n' \
        "MSRV $declared was not verified: rustup is unavailable in this environment." \
        "External builder: install Rust $declared (for example 'rustup toolchain install $declared --profile minimal --component clippy')," \
        "then run 'cargo +$declared test --locked --all-targets' and 'cargo +$declared clippy --locked --all-targets -- -D warnings'." \
        "The Nix dev shell provides the current stable toolchain and cannot substitute for this check." \
        "Use 'nix build .#checks.${system}.msrv' for the same 1.85 build inside Nix." >&2
    exit 2
fi

rustup toolchain install "$declared" --profile minimal --component clippy
cargo "+$declared" test --locked --all-targets
cargo "+$declared" clippy --locked --all-targets -- -D warnings
