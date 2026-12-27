// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks this repository against the rules of CLAUDE.md that a machine can check.

use metronome::{crates, rule, sources, tonewright, Check, Fault, Rule};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const ORDER: [&str; 4] = ["crates/dxgi-family", "crates/tessitura", "crates/tessitura-encode", "tools"];
// The kernels, the calls into them and the allocation of an image.
const UNSAFE: [&str; 7] = ["avx2.rs", "bc7.rs", "bc7/tests.rs", "blocks.rs", "floats.rs", "image.rs", "mips/squares.rs"];

fn unsafe_in_its_files() -> Rule<'static> {
    rule("unsafe-file", "write it in safe code, or move it to a file of the list in rules.rs", |repo| {
        let listed = |path: &str| path.strip_prefix("crates/tessitura/src/").is_some_and(|file| UNSAFE.contains(&file));
        repo.lines(&[".rs"]).filter(|line| line.text.contains("unsafe ") && !listed(line.path)).map(|line| line.fault("is unsafe")).collect()
    })
}

fn licence_beside_each_manifest() -> Rule<'static> {
    rule("crate-licence", "copy LICENSE beside the manifest, for the programs that gather notices", |repo| {
        let shipped = repo.packages().iter().filter(|package| package.is_in("crates"));
        shipped.filter(|package| repo.text(&package.file("LICENSE")) != repo.text("LICENSE")).map(|package| Fault::at(package.file("Cargo.toml"), "has no copy of LICENSE")).collect()
    })
}

#[test]
fn the_repository_holds_its_rules() {
    Check::new(ROOT, "tools/checks")
        .rules(tonewright::rules("GPL-3.0-or-later"))
        .rule(crates::order(&ORDER))
        .rule(crates::named("", &["crates"]))
        .rule(unsafe_in_its_files())
        .rule(licence_beside_each_manifest())
        // An optional, unshared list of words the repository must not hold, one a line.
        .rule(sources::banned("unsaid", sources::words_in(format!("{ROOT}/local/unsaid.txt"))))
        .hold();
}
