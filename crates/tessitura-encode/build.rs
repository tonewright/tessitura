// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Links the C++ runtime that Intel's prebuilt kernels need.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // intel_tex_2 0.5 links its prebuilt ASTC encoder, a C++ archive, without the C++ runtime it needs: MSVC finds it on
    // its own, GNU ld does not (`undefined symbol: __gxx_personality_v0` in Linux CI on 2026-10-10).
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if env == "gnu" && os != "windows" {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    } else if os == "macos" {
        println!("cargo:rustc-link-lib=dylib=c++");
    }
}
