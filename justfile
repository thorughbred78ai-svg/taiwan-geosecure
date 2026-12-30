default:
    @just --list

check:
    cargo check --workspace --all-targets

test:
    cargo test --workspace

build:
    cargo build --release --locked

audit:
    cargo audit

fmt:
    cargo fmt --check

lint:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Build the mdBook documentation site (requires mdbook)
docs:
    mdbook build

# Preview the documentation site locally
docs-serve:
    mdbook serve --open

# Lightweight benchmark harness (std only; BENCH_ITERS to scale)
bench:
    cargo run --release -p taiwan-geosecure --example bench

# Property/fuzz tests (proptest, stable toolchain)
fuzz-test:
    cargo test -p taiwan-geosecure --test property

# Type-check the optional OpenTelemetry feature
otel-check:
    cargo check -p taiwan-geosecure --features otel
