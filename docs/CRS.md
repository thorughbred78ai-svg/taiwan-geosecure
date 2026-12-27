# GeoCRS — CRS identification, validation, transformation / 座標系統

Creator: HHHuang. License: MIT. Module: `crates/geocrs` (v0.4.0).

## Supported CRS / 支援的座標系統

| Identifier | Name | Kind | Authority axis order | Units |
|---|---|---|---|---|
| `EPSG:3826` | TWD97 / TM2 zone 121 | projected | easting, northing | metre |
| `EPSG:4326` | WGS 84 | geographic 2D | **latitude, longitude** | degree |
| `CRS84` | WGS 84 (OGC CRS84) | geographic 2D | **longitude, latitude** | degree |

Accepted identifier forms: short code, OGC URN
(`urn:ogc:def:crs:EPSG::3826`, `urn:ogc:def:crs:OGC:1.3:CRS84`), OGC
URL (`http://www.opengis.net/def/crs/EPSG/0/3826`), and the registered
name `TWD97 / TM2 zone 121`.

Never guessed / 絕不臆測：missing identifier, bare `TWD97` (geographic
EPSG:3824 or projected EPSG:3826/3825?), bare `WGS84` (lat,lon or
lon,lat?), `EPSG:3825` (TM2 zone 119, Penghu/Kinmen/Matsu — not yet
supported, zone 121 is never substituted), and every other CRS return
`400` with `status: "cannot_judge"`. 無法判讀不代表安全。

## EPSG:3826 parameters / 參數

Transverse Mercator on Taiwan Datum 1997 (GRS 1980 ellipsoid,
a = 6 378 137 m, 1/f = 298.257222101): latitude of origin 0°,
central meridian 121°E, scale factor 0.9999, false easting
250 000 m, false northing 0 m. Area of use: Taiwan Island between
120°E and 122°E (bbox lon 119.99–122.06, lat 20.41–26.72).
Coordinates outside the area of use still convert but carry an
`out_of_area_of_use` warning.

## Axis order / 軸序

Transform input/output default to each CRS authority axis order and
can be declared explicitly with `input_axis_order` /
`output_axis_order` (`lon_lat`, `lat_lon`, `easting_northing`,
`northing_easting`); the orders used are echoed in the response and
`named_coordinates` repeats every result with explicit field names
(`longitude`/`latitude` or `easting_m`/`northing_m`). An axis order
that does not fit the CRS kind, out-of-range lon/lat, and TWD97
coordinates that look swapped (northing-sized easting) are refused
with `400` — values are never auto-swapped.

## Accuracy / 轉換精度

- Projection: Transverse Mercator series (EPSG Guidance Note 7-2
  formulas) on GRS 1980; error well under 1 mm inside the
  EPSG:3826 area of use. Round-trip TWD97→WGS 84→TWD97 is exact to
  <1e-9 degrees in tests.
- Datum: TWD97 ↔ WGS 84 uses the EPSG null transformation
  EPSG:3830 ("TWD97 to WGS 84 (1)", stated accuracy 1 m). TWD97 and
  WGS 84 coordinates are treated as identical; there is no
  epoch/plate-motion model and no local distortion grid.
- Overall: **~1 m class** — suitable for GIS display and analysis,
  **not** for cadastral boundary or centimetre-level surveying.
  整體約 1 m 等級，適用 GIS 顯示／分析，不適用地籍或公分級測量。

## API

`GET /api/crs` (public registry + accuracy);
`POST /api/crs/identify` `{"identifier": "EPSG:3826"}`;
`POST /api/crs/validate` with claimed metadata fields (identifier,
epsg_code, name, datum, ellipsoid, axis_order, units,
semi_major_axis_m, inverse_flattening, central_meridian_deg,
scale_factor, false_easting_m, false_northing_m) → `valid` report
listing every mismatch (unknown CRS → `400 cannot_judge`);
`POST /api/crs/transform`
`{"source_crs", "target_crs", "coordinates": [[x, y], ...],
"input_axis_order"?, "output_axis_order"?}` (1–1000 coordinates).
POST endpoints require `x-api-key` (503 `cannot_judge` when keys are
unconfigured), consistent with GeoProcess.
