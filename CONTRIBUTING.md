# Contributing to Tessitura

**Status:** built, 2026-12-25. The checks a change passes and how its commit is written.

Read [the rules](CLAUDE.md) and [what is whose](docs/DESIGN.md#scope), then search [the index](DECISIONS.md) for the
subject. Keep one change on a branch. For two at once use a worktree, each with its own `target`:
`git worktree add -b <topic> ../tessitura-<topic>`.

## Checks

While working, run the narrow test: `cargo test --locked -p <crate> <words>`. Before a commit, all of these:

```
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo test --locked -p tessitura --no-default-features
cargo doc --locked --workspace --all-features --no-deps
```

- **A change of speed** is measured before and after ([BENCHMARKS](docs/BENCHMARKS.md)).
- **A change a program would notice** has a line in the [CHANGELOG](CHANGELOG.md).
- **A change of dependencies** also runs `cargo deny --locked check licenses advisories sources bans`.

[The workflow](.github/workflows/check.yml) runs them on Windows, on Linux with an x86 and an ARM processor, and once a
week on a Mac, and checks that Rust 1.88 still builds the crates.

One more check needs [Metronome](https://github.com/tonewright/metronome), which is private for now: the rules our
repositories share, and every reader given files spoilt at random. It is a workspace of its own, so nothing above asks
for it, and whoever takes your change runs it:

```
cargo test --locked --manifest-path tools/checks/Cargo.toml
```

CI reads Metronome through the Tonewright Dependencies GitHub App, by the variable `DEPENDENCIES_APP_CLIENT_ID` and the
secret `DEPENDENCIES_APP_PRIVATE_KEY`.

## Fuzzing

`tools/spoilt` holds each reader as a function over any bytes, and `tools/fuzz` a fuzz target for each. A change to a
reader is fuzzed for some minutes before its commit. It needs Linux (WSL will do), a nightly and `cargo-fuzz`:

```
cargo run -p spoilt --example seeds -- tools/fuzz/corpus
cargo +nightly fuzz run --fuzz-dir tools/fuzz <reader> -- -malloc_limit_mb=600 -timeout=10
```

What it finds becomes a case in the reader's own tests; its corpus is not committed.

## Commits

One commit holds one whole change with its tests and docs. Its subject is a Conventional Commit of at most 72
characters: `type(scope): what is now true`. The type is `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`,
`ci`, `chore` or `revert`; the scope is a crate without its `tessitura-` or a doc's name, lowercased, and may be left out.
Never `!`.

The body says the cause, the numbers, which texels differ and why, and what was left out. Then the trailers:

| Trailer | On |
| :--- | :--- |
| `Release-note` | a `feat`, `fix` or `perf` a host would notice: one sentence of at most 140 characters, or `none` before the first release |
| `Issue`, `Regressed-by` | a change that answers one |
| `Reviewed` | every commit, last: the reviews that took place, and only those |

No attribution lines.

## Licence

A contribution is under [GPL-3.0-or-later](LICENSE). Code derived from elsewhere keeps its notices, and
[NOTICES](NOTICES.md) names the project, its licence and what was taken.
