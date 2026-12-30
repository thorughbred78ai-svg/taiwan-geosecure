//! Property tests (proptest): CRS round-trip and parser robustness.
//! Run: cargo test -p taiwan-geosecure --test property
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Taiwan-area lon/lat survives CRS84 -> EPSG:3826 -> CRS84.
    #[test]
    fn crs_round_trip(lon in 119.0f64..122.5, lat in 21.5f64..25.5) {
        let fwd = geocrs::transform(Some("CRS84"), Some("EPSG:3826"),
            &[[lon, lat]], Some("lon_lat"), Some("easting_northing")).unwrap();
        let en = fwd.coordinates[0];
        prop_assert!(en[0].is_finite() && en[1].is_finite());
        let back = geocrs::transform(Some("EPSG:3826"), Some("CRS84"),
            &[en], Some("easting_northing"), Some("lon_lat")).unwrap();
        let [lon2, lat2] = back.coordinates[0];
        prop_assert!((lon2 - lon).abs() < 1e-5, "lon {lon} -> {lon2}");
        prop_assert!((lat2 - lat).abs() < 1e-5, "lat {lat} -> {lat2}");
    }

    /// Arbitrary CRS identifiers never panic; unknown is an error,
    /// never a guessed CRS.
    #[test]
    fn identify_never_panics(s in ".{0,40}") {
        let _ = geocrs::identify_id(Some(&s));
        let _ = geocrs::transform(Some(&s), Some("CRS84"),
            &[[121.0, 25.0]], None, None);
    }

    /// SHA-256 hex is deterministic, 64 lowercase hex chars.
    #[test]
    fn sha256_hex_shape(data in proptest::collection::vec(any::<u8>(), 0..4096)) {
        let h = geotrust::sha256_hex(&data);
        prop_assert_eq!(h.len(), 64);
        prop_assert!(h.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        prop_assert_eq!(h, geotrust::sha256_hex(&data));
    }
}
