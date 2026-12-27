# Security Policy / 資安政策

- Report vulnerabilities privately to the maintainer (HHHuang) via GitHub
  security advisories; do not open public issues with exploit details.
- API keys: stored only as SHA-256 hashes in memory; plaintext only in a
  mode-600 env file outside the repo. Audit logs record key id, never keys.
- Default bind is loopback (127.0.0.1:8937); expose explicitly behind a
  reverse proxy with TLS if needed.
- Dependencies: cargo-audit in CI, Dependabot weekly, Renovate disabled.
- Releases: SHA256SUMS + cosign bundle; verify before running binaries
  with the repo public key: `cosign verify-blob --key cosign.pub
  --bundle taiwan-geosecure.cosign.bundle taiwan-geosecure`.
- 無法判讀 != 安全：未設定金鑰時受保護端點回 503 cannot_judge。
