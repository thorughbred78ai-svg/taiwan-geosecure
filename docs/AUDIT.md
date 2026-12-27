# Audit / 稽核與資安檢查

- `cargo audit` — dependency vulnerabilities (CI + local).
- Secret scan before every push/release (no keys in repo).
- Gateway audit endpoint: key id + decision only, never key material.
- cosign-signed releases with SHA256SUMS; verify with the repo public key
  process documented in SECURITY.md.
