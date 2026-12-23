// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

//! The committed names are those of the installed game, so that a later one cannot move them.

const RECORDED: &str = include_str!("../bindgen/names.txt");
const CURRENT: &str = include_str!(concat!(env!("OUT_DIR"), "/names.txt"));

#[test]
fn every_name_is_recorded() {
    if std::env::var_os("VSFERRIS_RECORD_NAMES").is_some() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/bindgen/names.txt");
        std::fs::write(path, CURRENT).expect("the names file can be written");
        return;
    }
    assert!(
        RECORDED == CURRENT,
        "the game has names that are not recorded: run `just names`, and read the diff"
    );
}
