# Vendored XJTU Login Core

This directory is a source copy of the `xjtu-login-core` library (MIT), used by
`src-tauri` through a path dependency.

- Upstream: `https://github.com/haiziyao/XJTU-Login-Core` (the upstream
  repository has no published history yet).
- Vendored on 2026-12-05 so GitHub Actions and release builds do not depend on a
  sibling checkout outside the repository.
- To update: copy `src/`, `Cargo.toml`, `LICENSE` and `README.md` from upstream,
  keep the package name and version, then run `cargo test
  --locked --manifest-path src-tauri/Cargo.toml` and `cargo clippy`.
