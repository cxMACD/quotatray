## Summary / 变更摘要

- 

## Verification Checklist / 自测清单

- [ ] `npm test` & `npm run build` pass with 0 errors
- [ ] `cargo test` & `cargo clippy --all-targets -- -D warnings` pass in `src-tauri/`
- [ ] External files/databases (if any) are accessed strictly **read-only**
- [ ] No raw tokens/cookies/keys can leak into error messages (`redact_secrets` verified)
- [ ] Clean-room **MIT** compatible (no code copied from AGPL/GPL projects)
