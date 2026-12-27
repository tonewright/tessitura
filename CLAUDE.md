# Working in Tessitura

The rules of this repository, for people and agents alike. [CONTRIBUTING](CONTRIBUTING.md) has the commands to run and the
commit format.

Before you change something:

1. Look at the working tree, and leave other people's changes alone.
2. Read [DESIGN](docs/DESIGN.md). It says whether a change belongs in Tessitura at all, and why the interface is as it is.
3. Find the code that already does what you need, and its tests.

## Layout

A crate in `crates` depends only on those above it in this table.

| Crate | Holds |
| :--- | :--- |
| `dxgi-family` | DXGI's format numbers, names and relatives |
| `tessitura` | formats, DDS, PNG and JPEG, decoding, mip levels and sampling |
| `tessitura-encode` | encoding |

`tools` holds what is not a library: `spoilt`, a function for each reader; `fuzz`, which runs those on damaged files;
`checks`, which tests the rules below; and `rivals`, which times other decoders. All but `spoilt` are workspaces of their
own.

## Rules

**Textures**

- **Texels do not change by accident.** A decode, a mip level or an encode gives the same bytes as before. If it does not,
  the change says which differ and why, and raises `tessitura::READING`.
- **A fast path equals its plain version**, and a test compares them in every mode.
- **Check every byte.** A size is compared with the bytes available before it is used. A damaged file gives an error that
  says what is wrong. It never causes a panic, a hang or unbounded memory. Every reader has a function in `tools/spoilt`.
- **Never guess.** An unknown format gives an error that names it.
- **No opinion on a picture**, and no game's name in the code. What a texture is for is the caller's business.
- **A library has no side effects.** It opens no file, writes nothing, logs nothing and reads no setting.
- **Measure speed** before and after a change, and put both in the commit. The caller keeps the buffers.
- **`unsafe` stays in the files that `tools/checks/rules.rs` lists**, and each block says why it is sound.

**Code**

- **One implementation of each thing.** Find the existing one first. A replacement deletes the old one.
- **Small crates, small files.** A crate has one subject and at most 5,000 lines of code without its tests; a file at most
  500, tests included. No `util`, `common`, `helpers` or `misc`.
- **Few abstractions.** Write the plain code first, and add an interface at the second use.
- **Fix the cause where it is.** If a change only hides a problem, say so.
- **Few dependencies**, each named once in the root manifest. A commit that adds one says what it saves.
- **Comments document the public API**: what an item does and when it fails, never its signature again. New private code
  and tests have none, except for a hazard the code cannot show.
- **Never run `cargo fmt`.** The code is formatted by hand.

**Tests**

- **One test for each claim**, named as the claim. Extend the test that covers the subject before you add another.
- **A fixed bug leaves a test** that failed before the fix.
- **No test measures time, reads somebody else's file or leaves a file on the disk.**

**Docs**

- **Each fact is in one place**, and other docs link to it. A reader who has not seen the code must understand it. Use
  plain, short sentences in the present tense.
- A doc says what is true now. History belongs in commit messages.
- A doc in `docs/` opens with `**Status:**` (built, partly built, design, superseded or record), a date and what it covers,
  under 300 characters. It has at most 200 lines and a row in [DECISIONS](DECISIONS.md).
- A change to the interface updates [DESIGN](docs/DESIGN.md) in the same commit, with the reason for the choice.

`cargo test --manifest-path tools/checks/Cargo.toml` tests the layout, the sizes, where `unsafe` is, the licence headers and
the docs, with [Metronome](https://github.com/tonewright/metronome). What is over a limit today is listed in
`tools/checks/over.txt`, and that list only shrinks.

## Working

- Finish one feature or one fix at a time, with its tests and docs.
- Somebody who did not write a large change reviews its code, design and speed. The commit names only the reviews that took
  place.
- Push nothing without the owner's word.
