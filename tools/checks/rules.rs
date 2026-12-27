// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks this repository against the rules of CLAUDE.md that a machine can check.

use metronome::{House, Order};

const CRATES: [&str; 3] = ["dxgi-family", "tessitura", "tessitura-encode"];
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const fn house<'a>(unsaid: &'a [&'a str]) -> House<'a> {
    House { root: ROOT, checks: "tools/checks", order: Order::Row(&CRATES), prefix: Some(""), unsaid }
}

#[test]
fn the_repository_holds_its_rules() {
    // An optional, unshared list of words the repository must not hold, one a line.
    let unsaid = std::fs::read_to_string(format!("{ROOT}/local/unsaid.txt")).unwrap_or_default();
    let unsaid: Vec<&str> = unsaid.lines().filter(|word| !word.is_empty()).collect();
    house(&unsaid).hold();
}

#[test]
fn unsafe_code_is_the_kernels_the_calls_into_them_and_the_allocation_of_an_image_alone() {
    let held = ["avx2.rs", "bc7.rs", "bc7/tests.rs", "blocks.rs", "floats.rs", "image.rs", "mips/squares.rs"].map(|file| format!("crates/tessitura/src/{file}"));
    let repo = house(&[]).read();
    let elsewhere: Vec<&str> = repo.files(&[".rs"]).filter(|(at, text)| text.contains("unsafe ") && !held.iter().any(|one| one == at) && *at != "tools/checks/rules.rs").map(|(at, _)| at).collect();
    assert!(elsewhere.is_empty(), "{elsewhere:?}");
}

#[test]
fn every_crate_carries_the_licence_beside_its_manifest_for_the_programs_that_gather_notices() {
    let repo = house(&[]).read();
    let without: Vec<&str> = CRATES.into_iter().filter(|one| repo.text(&format!("crates/{one}/LICENSE")) != repo.text("LICENSE")).collect();
    assert!(without.is_empty(), "{without:?}");
}
