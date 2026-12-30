## Summary

<!-- Briefly describe what changed and why. Link related issues with `Closes #...`. -->

## Verification

<!-- Check the focused verifications run locally; CI covers macOS + Windows. -->

- [ ] `(cd ext/kanon-native && cargo fmt --check && cargo clippy --all-targets -- -D warnings)`
- [ ] `(cd ext/kanon-native && cargo test)` (or focused `--test workspace` / `--test bridge --test declarations`)
- [ ] `biome check .`
- [ ] `nsh check --format json` (`ok: true, errors: 0, warnings: 0`) and `nsh build` (zero warnings)
- [ ] `nsh test` (or focused `src/**/*.test.ts`, `tests/<name>.test.tsx`, `App.test.tsx --trace`)
- [ ] `nsh test EditorComposition.test.tsx --target macos|windows` (only when touching editor / IME / native focus)

## Review Focus

<!-- Highlight any subtle invariants, migrations, or UI behaviors reviewers should pay attention to. -->
