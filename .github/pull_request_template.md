## Summary
<!-- Briefly describe what changed and why. Link related issues with `Closes #...`. -->

## Verification
<!-- Check the focused verifications run locally; CI covers macOS + Windows. -->
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test` (or focused `--test workspace` / `--test ui <module>::`)
- [ ] `nsh check` and `nsh test App.test.tsx` (when changing `#[native_module]`, `nsh.json`, or `*.test.tsx`)
- [ ] `nsh test EditorComposition.test.tsx --target macos|windows` (only when touching editor / IME / native focus)

## Review Focus
<!-- Highlight any subtle invariants, migrations, or UI behaviors reviewers should pay attention to. -->
