# Solar Calendar engineering guidelines

Keep this a single Rust 2024 Cargo package with a testable library and one CLI. Work offline at generation time: pure UTC astronomical calculations feed a local-day calendar model, a deterministic SVG renderer, and finally atomic per-file output. The configured timezone determines civil-day boundaries, including DST and polar/date-line edge cases; geometric solar-center altitude −0.833° defines daylight.

Use the pinned solunatus 0.8.1 without default features. Its solar positions are geometric, even though its prose describes an apparent Sun; its event times are approximate and must not replace refined crossings for daylight intervals. Check `cargo fmt`, clippy with warnings denied, relevant tests, and a release build after changes. Inspect both rendered SVG themes when rendering changes.

Generated art contains only date metadata, not invocation time or file paths. Keep network and Git operations out of the CLI. The included workflows are publication infrastructure, not part of local execution. Avoid extra services, cache layers, frameworks, and feature-only modules.
