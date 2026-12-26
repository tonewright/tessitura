# Working in Tessitura

**Status:** built, 2026-12-25. The rules of this repository, for people and agents alike.

Tessitura turns a texture's bytes into texels, and texels into a texture's bytes. It is a library for anyone who makes a
tool or a renderer; Overtone is its first user. It says what a texture holds, never what it is for.

## Start with the subject

1. Look at the working tree, and leave what somebody else changed there alone.
2. Search [DECISIONS.md](DECISIONS.md) for the subject and read the docs it names. Whether a change is Tessitura's at all
   is [DESIGN](docs/DESIGN.md)'s Scope; what it costs is [BENCHMARKS](docs/BENCHMARKS.md).
3. Find the code that already does what you need, and its tests.

## Rules

- **Texels do not move.** A decode, a fold or an encode gives the same bytes as before, or the change says which differ
  and why, and moves `tessitura::READING`: a host keeps what it learnt from them.
- **A kernel equals its plain twin**, held by a test over every mode, and is chosen by what the processor has.
- **Every byte is checked.** A file is untrusted: a size is held against the bytes there are before it is used. A malformed
  file is refused with what is wrong; it never panics, hangs or takes a machine's memory. A reader added or changed joins
  `tools/spoilt`, whose readers `tools/checks` gives files spoilt at random and the fuzzer runs ([CONTRIBUTING](CONTRIBUTING.md)).
- **Never a guess.** A format not known is refused by name.
- **No opinion on a picture**, and no game or mod in the code: what a texture is for is the caller's.
- **No effects.** A library crate opens no file, writes nothing, reads no setting and logs nothing.
- **Speed is measured, never claimed**: before and after, in the commit. Buffers are the caller's to keep, and nothing is
  copied to be tidy.
- **`unsafe` stays where [DESIGN](docs/DESIGN.md) decision 6 puts it**, each block with what makes it sound beside it.
- **One subject, one implementation.** Find the existing one first. A replacement deletes the old one in the same change.
- **Small crates, small files.** A crate is one subject, at most 5,000 lines of code, its tests aside; a file at most 500,
  tests included. No crate, folder or file is called `util`, `common`, `helpers` or `misc`. A crate uses only those
  before it: `dxgi-family`, `tessitura`, `tessitura-encode`.
- **Few abstractions.** Write the plain thing, and cut an interface at the second example.
- **Fix the cause where it lives.** A mitigation is called one.
- **Comments are for the public API**: one or two lines saying what an item does and what it refuses, never restating its
  signature. New private code and tests carry none, but for a hazard the code cannot state. History and reasons go in the
  commit message.
- **Every test earns its place.** One test a claim, named as the claim. No test asserts a time it measured, reads a file
  of somebody else's or leaves anything on the disk. Every bug fixed leaves a case that failed before it.
- **Words**: plain, short, present tense, for a reader who has not seen the code.
- **Never run `cargo fmt`.** The code is hand-formatted.
- **Dependencies are few and named once**, in the root manifest. A new one says in its commit what it saves.

`cargo test --manifest-path tools/checks/Cargo.toml`, by [Metronome](https://github.com/tonewright/metronome)'s test and two of its own, holds the order,
the sizes, where `unsafe` is, the licence header, names that say nothing, a machine's path, comments that point at another
repository's records, and the docs' status, length, links and index. What is over a ceiling today is listed in
`tools/checks/over.txt`, and that list only shrinks.

## Working

- One feature or one defect at a time, whole with its tests and docs. The checks it passes and its commit are
  [CONTRIBUTING](CONTRIBUTING.md)'s.
- A substantial change is reviewed for code, architecture and performance by somebody who did not write it; a small one in
  place. Its commit names only the reviews that took place.
- A choice that moves the interface is written in DESIGN in the same commit, with what it beat.
- Nothing is pushed and no repository is made public without the owner's word.

## Docs

- A **subject doc** says how one part works now, a **decision** records a choice and what it beat, a **record** is only
  added to. Each fact is stated once and linked from elsewhere; history is git's.
- A decision says what holds now. The change that makes it false rewrites it where it stands, its number kept and what
  it replaced a line of what it beat; no doc amends or supersedes another.
- A doc opens with `**Status:**`, one of built, partly built, design or record, a date and what it covers,
  under 300 characters. It has at most 24,000 characters of text outside code blocks and 200 lines, and a row in
  DECISIONS.
