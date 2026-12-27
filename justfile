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
