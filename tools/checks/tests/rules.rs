// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use checks::{code_lines, crates, doc_text, files, root, spelled, status, tests, text, CRATE_CEILING, DOC_CEILING, DOC_LINES, FILE_CEILING, STATUS_CEILING};

fn none(faults: Vec<String>) {
    assert!(faults.is_empty(), "\n{}\n", faults.join("\n"));
}

fn listed() -> BTreeMap<String, usize> {
    let list = std::fs::read_to_string(root().join("tools/checks/over.txt")).unwrap();
    let rows = list.lines().filter(|line| !line.is_empty() && !line.starts_with('#'));
    rows.map(|row| row.split_once(' ').unwrap()).map(|(count, path)| (path.to_string(), count.parse().unwrap())).collect()
}

fn over(measured: BTreeMap<String, usize>, ceiling: usize, whole: impl Fn(&str) -> bool) -> Vec<String> {
    let listed = listed();
    let grown = measured.iter().filter_map(|(path, &count)| {
        let most = listed.get(path).copied().unwrap_or(ceiling);
        (count > most).then(|| format!("{path} holds {count}, over {most}"))
    });
    let stale = listed.iter().filter(|(path, _)| whole(path)).filter_map(|(path, &most)| {
        let count = measured.get(path).copied().unwrap_or(0);
        (count < most).then(|| format!("{path} is listed at {most} and holds {count}: {}", if count > ceiling { "list it at that" } else { "take its row out" }))
    });
    grown.chain(stale).collect()
}

#[test]
fn a_crate_uses_only_those_before_it_in_the_order() {
    let crates = crates().unwrap();
    let places: BTreeMap<&str, usize> = crates.iter().map(|one| (one.name.as_str(), one.place)).collect();
    let after = |one: &checks::Crate| one.uses.iter().filter(|used| places.get(used.as_str()).is_some_and(|&place| place >= one.place)).map(|used| format!("{} uses {used}", one.name)).collect::<Vec<_>>();
    none(crates.iter().flat_map(after).collect());
}

#[test]
fn unsafe_code_is_the_kernels_and_the_allocation_of_an_image_alone() {
    let held = ["crates/tessitura/src/bc7/avx2.rs", "crates/tessitura/src/bc7.rs", "crates/tessitura/src/bc7/tests.rs", "crates/tessitura/src/image.rs"];
    let word = ["uns", "afe "].concat();
    let unsafes = files(&[".rs"]).into_iter().filter(|at| text(at).contains(&word)).map(|at| spelled(&at));
    none(unsafes.filter(|at| !held.contains(&at.as_str())).collect());
}

#[test]
fn no_file_is_over_its_ceiling_but_the_listed_which_only_shrink() {
    let measured = files(&[".rs"]).iter().map(|at| (spelled(at), code_lines(&text(at)))).collect();
    none(over(measured, FILE_CEILING, |path| path.ends_with(".rs")));
}

#[test]
fn no_crate_is_over_its_ceiling_but_the_listed_which_only_shrink() {
    let rust = files(&[".rs"]);
    let measured = crates().unwrap().into_iter().map(|one| {
        let own = rust.iter().filter(|at| at.starts_with(one.folder.join("src")) && !tests(at));
        (spelled(&one.folder), own.map(|at| code_lines(&text(at))).sum())
    });
    none(over(measured.collect(), CRATE_CEILING, |path| path.starts_with("crates/") && !path.ends_with(".rs")));
}

#[test]
fn every_source_names_its_licence() {
    let lacking = files(&[".rs"]).into_iter().filter(|at| !text(at).contains("SPDX-License-Identifier: GPL-3.0-or-later"));
    none(lacking.map(|at| spelled(&at)).collect());
}

#[test]
fn nothing_is_named_for_having_no_subject() {
    let grab = ["util", "utils", "common", "helpers", "misc"];
    let named = files(&[".rs", ".toml"]).into_iter().filter(|at| at.components().any(|part| grab.contains(&part.as_os_str().to_string_lossy().trim_end_matches(".rs"))));
    none(named.map(|at| spelled(&at)).collect());
}

#[test]
fn no_doc_is_over_its_ceiling_but_the_listed_which_only_shrink() {
    let measured = files(&[".md"]).iter().map(|at| (spelled(at), doc_text(&text(at)))).collect();
    none(over(measured, DOC_CEILING, |path| path.ends_with(".md")));
    none(files(&[".md"]).iter().filter(|at| text(at).lines().count() > DOC_LINES).map(|at| spelled(at)).collect());
}

#[test]
fn every_doc_opens_with_its_status() {
    let kinds = ["built, ", "partly built, ", "design, ", "superseded, ", "record, "];
    let told = |at: &std::path::PathBuf| status(&text(at)).is_some_and(|status| kinds.iter().any(|kind| status.starts_with(kind)) && status.chars().count() < STATUS_CEILING);
    let docs = files(&[".md"]).into_iter().filter(|at| !at.starts_with(".github") && *at != std::path::Path::new("AGENTS.md"));
    none(docs.filter(|at| !told(at)).map(|at| spelled(&at)).collect());
}

#[test]
fn every_doc_has_a_row_in_the_index() {
    let index = text(std::path::Path::new("DECISIONS.md"));
    let docs = files(&[".md"]).into_iter().filter(|at| at.starts_with("docs"));
    none(docs.map(|at| spelled(&at)).filter(|at| !index.contains(&format!("]({at})"))).collect());
}

#[test]
fn every_link_of_a_doc_lands_in_the_repository() {
    let broken = files(&[".md"]).into_iter().flat_map(|at| {
        let folder = root().join(&at).parent().unwrap().to_path_buf();
        let text = text(&at);
        let links = text.match_indices("](").map(|(from, _)| &text[from + 2..]).filter_map(|rest| rest.split_once(')')).map(|(to, _)| to.to_string());
        let gone = links.filter(|to| !to.starts_with("http") && !to.starts_with('#')).filter(|to| !folder.join(to.split('#').next().unwrap()).exists());
        gone.map(|to| format!("{} links {to}", spelled(&at))).collect::<Vec<_>>()
    });
    none(broken.collect());
}

#[test]
fn no_source_points_at_another_repositorys_records() {
    let marks = [["FIND", "INGS "].concat(), ["BU", "GS "].concat(), ["runtime/over", "tone"].concat(), ["over", "tone_"].concat(), ["over", "tone-"].concat(), ["fnv", "-hash"].concat(), ["Tim", "bre"].concat(), ["WW", "MI"].concat(), ["XX", "MI"].concat()];
    let folder = ["do", "cs/"].concat();
    let elsewhere = |line: &str| line.match_indices(folder.as_str()).any(|(at, _)| line[at..].split_once(".md").is_some_and(|(doc, _)| !root().join(format!("{doc}.md")).exists()));
    let decided = |line: &str| line.split("decision ").skip(1).any(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    let pointing = files(&[".rs", ".toml", ".json"]).into_iter().flat_map(|at| {
        let text = text(&at);
        let lines = text.lines().enumerate().filter(|(_, line)| elsewhere(line) || decided(line) || marks.iter().any(|mark| line.contains(mark.as_str())));
        lines.map(|(n, line)| format!("{}:{} {}", spelled(&at), n + 1, line.trim())).collect::<Vec<_>>()
    });
    none(pointing.collect());
}

#[test]
fn no_file_holds_a_key_or_a_machines_path() {
    let key = |line: &str| line.split(|c: char| !c.is_ascii_hexdigit()).any(|run| run.len() == 64);
    let drive = |line: &str| line.as_bytes().windows(3).any(|at| at[0].is_ascii_uppercase() && at[1] == b':' && at[2] == b'\\');
    let homes = [["/ho", "me/"].concat(), ["/Us", "ers/"].concat(), ["App", "Data"].concat()];
    let holding = files(&[".rs", ".toml", ".cs", ".csproj", ".md", ".yml"]).into_iter().flat_map(|at| {
        let text = text(&at);
        let lines = text.lines().enumerate().filter(|(_, line)| key(line) || drive(line) || homes.iter().any(|home| line.contains(home.as_str())));
        lines.map(|(n, _)| format!("{}:{}", spelled(&at), n + 1)).collect::<Vec<_>>()
    });
    none(holding.collect());
}

#[test]
fn no_source_names_a_game_or_the_studio_of_one() {
    let names = [["Ku", "ro"].concat(), ["Wuth", "ering"].concat(), ["Zen", "less"].concat(), ["Game/A", "ki"].concat(), ["Content/A", "ki"].concat()];
    let naming = files(&[".rs", ".toml", ".cs"]).into_iter().flat_map(|at| {
        let text = text(&at);
        let lines = text.lines().enumerate().filter(|(_, line)| names.iter().any(|name| line.to_lowercase().contains(&name.to_lowercase())));
        lines.map(|(n, line)| format!("{}:{} {}", spelled(&at), n + 1, line.trim())).collect::<Vec<_>>()
    });
    none(naming.collect());
}

#[test]
fn every_crate_carries_the_licence_beside_its_manifest_for_the_programs_that_gather_notices() {
    let whole = std::fs::read(root().join("LICENSE")).unwrap();
    let own = crates().unwrap().into_iter().map(|one| one.folder.join("LICENSE")).filter(|at| spelled(at).starts_with("crates/"));
    none(own.filter(|at| std::fs::read(at).ok().as_ref() != Some(&whole)).map(|at| format!("{} is not the licence", spelled(&at))).collect());
}
