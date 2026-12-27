# Build / 建置

```sh
cargo test --workspace
cargo build --release --locked
./target/release/taiwan-geosecure   # 127.0.0.1:8937
```

Rust stable, edition 2021. Linux/Windows/macOS. Release profile: LTO fat,
panic=abort (bind errors exit 1 gracefully, no coredump). Verify release
binaries with SHA256SUMS and cosign bundle before running.
