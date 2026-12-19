// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use mint::update::{apt_argv, parse_source_line, parse_upgradable, UpdateAction};

#[test]
fn parse_source_line_parses_deb_and_skips_comments() {
    // Arrange
    let line = "deb https://deb.debian.org/debian trixie main contrib";
    let comment = "# deb https://example.invalid/debian trixie main";

    // Act
    let parsed = parse_source_line(line).expect("parse deb line");
    let skipped = parse_source_line(comment);

    // Assert
    assert_eq!(parsed.kind, "deb");
    assert_eq!(parsed.suite, "trixie");
    assert!(skipped.is_none());
}

#[test]
fn apt_argv_simulate_includes_dash_s_and_upgradable_parses_list() {
    // Arrange
    let listing = "Listing...\ncurl/stable 8.10.1-1 amd64 [upgradable from: 8.5.0-1]\n";

    // Act
    let argv = apt_argv(UpdateAction::UpgradeSelected, &["curl"], true);
    let entries = parse_upgradable(listing);

    // Assert
    assert!(argv.iter().any(|a| a == "-s" || a == "--simulate"));
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "curl");
}
