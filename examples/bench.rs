//! Lightweight benchmark harness (std only, no criterion).
//! Run: cargo run --release -p taiwan-geosecure --example bench
use std::hint::black_box;
use std::time::Instant;

fn bench(name: &str, iters: u32, mut f: impl FnMut()) {
    f(); // warm-up
    let t = Instant::now();
    for _ in 0..iters {
        f();
    }
    let ns = t.elapsed().as_nanos() as f64 / iters as f64;
    println!("{name:<42} {ns:>12.1} ns/op  ({iters} iters)");
}

fn main() {
    let iters: u32 = std::env::var("BENCH_ITERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    // 1,000 Taiwan-area coordinates, CRS84 -> EPSG:3826.
    let coords: Vec<[f64; 2]> = (0..1000)
        .map(|i| {
            [
                119.5 + (i % 100) as f64 * 0.03,
                21.9 + (i / 100) as f64 * 0.3,
            ]
        })
        .collect();
    bench("geocrs::transform 1000 pts CRS84->3826", iters, || {
        let r = geocrs::transform(
            Some("CRS84"),
            Some("EPSG:3826"),
            black_box(&coords),
            Some("lon_lat"),
            Some("easting_northing"),
        );
        black_box(r.map(|v| v.coordinates.len()).unwrap_or(0));
    });
    let payload = vec![b'x'; 64 * 1024];
    bench("geotrust::sha256_hex 64KiB", iters, || {
        black_box(geotrust::sha256_hex(black_box(&payload)).len());
    });
    bench("geocrs::identify_id EPSG:3826", iters * 100, || {
        black_box(geocrs::identify_id(black_box(Some("EPSG:3826"))).is_ok());
    });
}
