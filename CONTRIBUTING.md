# Contributing to Tessitura

Bug reports, questions and fixes are welcome. Before a larger change, read [what belongs here](docs/DESIGN.md#scope) and
open an issue. You need Rust, installed with rustup. On Linux you also need `g++`.

For a texture issue, give the format, dimensions, mip count, tool that wrote it, failing call and
expected texels. Include the revision, platform and a comparison with another decoder if available.
Use a texture you made yourself. If a change affects texels, identify them and raise `READING`.

## Checks

While you work, run the tests of one crate, such as `cargo test --locked -p tessitura mips`. Before you open a pull
request, run these:

```sh
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo test --locked --manifest-path tools/checks/Cargo.toml
cargo test --locked -p tessitura --no-default-features
cargo doc --locked --workspace --all-features --no-deps
```

The third tests [the rules](CLAUDE.md) that a machine can check. Do not run `cargo fmt`: the code is formatted by hand.

| If you change | Also |
| :--- | :--- |
| Speed | [measure it](docs/BENCHMARKS.md#measure-it-yourself) before and after |
| The texels a decoder gives | say which differ and why, and raise `tessitura::READING` |
| A reader | [fuzz it](#fuzzing) |
| Something a program would notice | add a line to the [changelog](CHANGELOG.md) |
| A dependency | `cargo install cargo-deny`, then `cargo deny --locked check licenses advisories sources bans` |

[CI](.github/workflows/check.yml) runs the checks on Windows, on Linux with x86 and ARM, and with Rust 1.88.
[A weekly run](.github/workflows/weekly.yml) adds macOS and fuzzing.

Use pictures you made yourself. Do not commit a game's files or a path from your machine.

## Fuzzing

`tools/spoilt` has a function for each reader that takes any bytes, and `tools/fuzz` has a fuzz target for each. Fuzz a
reader you changed for a few minutes. This needs Linux or WSL, a nightly toolchain and `cargo-fuzz`. If you cannot run it,
say so in the pull request, and a maintainer will.

```sh
cargo run --locked -p spoilt --example seeds -- tools/fuzz/corpus
cargo +nightly fuzz run --target x86_64-unknown-linux-gnu --fuzz-dir tools/fuzz <reader> -- -malloc_limit_mb=600 -timeout=10
```

The readers are `dds`, `levels` and `picture`. Turn what the fuzzer finds into a test of that reader. Do not commit the
corpus.

## Commits

One commit holds one whole change, with its tests and docs. The subject is a [Conventional
Commit](https://www.conventionalcommits.org) of at most 72 characters: `type(scope): what is now true`. The type is `feat`,
`fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore` or `revert`. The scope is a crate without its
`tessitura-`, or a doc, in lower case; it can be left out. Do not use `!`.

The body gives the cause, the times before and after if speed is the point, which texels differ, and what was left out. The
trailers follow:

| Trailer | When |
| :--- | :--- |
| `Release-note` | on a `feat`, `fix` or `perf` that a program would notice: one sentence of at most 140 characters |
| `Issue`, `Regressed-by` | when the commit answers one |
| `Reviewed` | on every commit on `main`, last: the reviews that took place. The maintainer who merges it adds this |

Do not add lines that credit a tool.

A contribution is under [GPL-3.0-or-later](LICENSE). If you bring in code from elsewhere, keep its notices and name it in
[NOTICES](NOTICES.md).

## Make a release

For a maintainer. A patch version breaks no caller; before 1.0, a minor version may.

1. Set `version` in `Cargo.toml`, run `cargo check --workspace`, and do the same for `tools/fuzz` and `tools/rivals` with
   `--manifest-path`, so that every lock file has the new version. Put the new tag in the [README](README.md), and give the
   version a heading in the [changelog](CHANGELOG.md), with how to move if the interface changed.
2. Merge that to `main`, and wait until its checks are green.
3. Tag that commit `v<version>`, push the tag and publish a GitHub release with the changelog's section. A tag never
   moves: fix a mistake with a new version.
