# Translating TreeLens

TreeLens has first-class multilingual support with **compile-time completeness verification**. Every UI string is a field on `src/i18n/mod.rs::Strings`, meaning the Rust compiler guarantees no language can ever be missing a label.

## Currently Supported Languages

| Code | Language | File |
| :--- | :--- | :--- |
| `en` | English (Default) | `src/i18n/en.rs` |
| `it` | Italiano | `src/i18n/it.rs` |
| `es` | Español | `src/i18n/es.rs` |
| `fr` | Français | `src/i18n/fr.rs` |
| `de` | Deutsch | `src/i18n/de.rs` |
| `pt` | Português | `src/i18n/pt.rs` |
| `nl` | Nederlands | `src/i18n/nl.rs` |
| `pl` | Polski | `src/i18n/pl.rs` |

## Adding a New Language (5 Minutes)

1. Copy `src/i18n/en.rs` to `src/i18n/<code>.rs` (using the ISO 639-1 two-letter code, e.g., `src/i18n/sv.rs`).
2. Translate all string literals in `pub const STRINGS: Strings = Strings { ... };`.
3. Register the module and enum variant in `src/i18n/mod.rs`:
   - `mod sv;`
   - Add `Language::Sv` to the `Language` enum and `Language::ALL` array.
   - Wire up `code()`, `native_name()`, `from_code()`, and `strings()`.
4. Run `cargo test --all-targets` to verify completeness and formatting.
5. Open a Pull Request!
