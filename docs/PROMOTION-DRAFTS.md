# Promotion drafts — NOT POSTED

Drafts prepared 2027-01-02 for Frank to review and post personally.
Nothing here has been submitted anywhere.

## r/gis draft

Title: Taiwan GeoSecure (MIT, Rust): hash-chained provenance + OGC API
foundations + security gateway for geospatial data

Body:
I maintain a small Rust service that treats geospatial data integrity as
a first-class feature: SHA-256 dataset manifests with provenance hash
chains (GeoTrust), a metadata catalogue bound to those manifests,
spatial processing with reproducible records, CRS validation
(TWD97/EPSG:3826 <-> WGS 84), incremental OGC API - Features / EDR /
Records / Tiles foundation endpoints, evidence records for analysis
results, and a security gateway (hashed API keys with rotation,
rate limiting, hash-chained audit log).

Honest limits: OGC endpoints are self-tested only,
`conformance_claimed: false` — no official certification. Missing
evidence is reported as `cannot_judge`, never as "safe".
Static demo (screenshot + synthetic sample):
https://thorughbred78ai-svg.github.io/flagship-demo.html#taiwan-geosecure
Repo: https://github.com/thorughbred78ai-svg/taiwan-geosecure
Feedback welcome, especially on the evidence-record model.

## Show HN draft

Title: Show HN: GeoSecure – geospatial data integrity and evidence
records in one Rust binary

Body:
Taiwan GeoSecure is a local-first Rust service (binds 127.0.0.1 by
default) combining dataset integrity manifests, a geospatial catalogue,
spatial processing, OGC API foundations, time-series observations,
auditable evidence records and an API security gateway. Design rule:
when data or evidence is missing the answer is `cannot_judge` — never
fabricated, never presented as safe. No cloud key required; local AI
routing keeps secrets on-device.
Repo: https://github.com/thorughbred78ai-svg/taiwan-geosecure
Static demo: https://thorughbred78ai-svg.github.io/flagship-demo.html#taiwan-geosecure
