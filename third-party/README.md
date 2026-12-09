# Third-party path dependencies

`wprs-php-migrate` vendors `miniz_oxide` and `adler2` as path dependencies so
ZIP deflate extraction works when crates.io is unreachable.

These trees were cloned from upstream GitHub. Prefer crates.io versions when
the registry is available by switching the migrate crate back to versioned
deps; keep path deps for offline/air-gapped builds.
