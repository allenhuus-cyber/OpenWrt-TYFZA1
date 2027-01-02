// SPDX-License-Identifier: GPL-2.0-or-later
//! Minimal reader for the UCI configuration subset used by the PON daemons.
//!
//! The former C daemons linked `libuci` to look up string options from
//! `/etc/config/pon` with a fallback to the factory copy in
//! `/var/run/tyfza1-factory/pon_factory`. They never wrote UCI state, so a
//! small read-only parser removes the `libuci` dependency from the Rust
//! control plane while keeping identical lookup semantics:
//!
//! * the user section is the named section `pon` of `<config-dir>/pon`;
//! * the factory section is the named section `pon` of
//!   `<factory-dir>/pon_factory`, ignored when the file or section is missing;
//! * `option()` returns the first user value that is present and non-empty,
//!   otherwise the factory value (which may itself be empty);
//! * a missing user package or missing user section is `-ENOENT`.

use std::path::Path;

use tyfza1_support::errno;

/// Default directory holding UCI packages (`/etc/config/pon`).
pub const DEFAULT_CONFIG_DIR: &str = "/etc/config";
/// Runtime directory holding the factory-generated `pon_factory` package.
pub const FACTORY_CONFIG_DIR: &str = "/var/run/tyfza1-factory";

/// One UCI section with its options in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub kind: String,
    pub name: Option<String>,
    options: Vec<(String, String)>,
}

impl Section {
    /// First value stored for `key`, if any.
    pub fn option(&self, key: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }
}

/// One parsed UCI package file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    pub sections: Vec<Section>,
}

impl Package {
    /// Parse UCI text. `config`, `option` and `list` statements are understood;
    /// other keywords and malformed statements are skipped.
    pub fn parse(text: &str) -> Package {
        let mut package = Package::default();
        for raw_line in text.lines() {
            let line = raw_line.trim_end_matches('\r');
            let trimmed = line.trim_start_matches([' ', '\t']);
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let tokens = match tokenize(trimmed) {
                Some(tokens) if !tokens.is_empty() => tokens,
                _ => continue,
            };
            match tokens[0].as_str() {
                "config" => {
                    if tokens.len() >= 2 {
                        package.sections.push(Section {
                            kind: tokens[1].clone(),
                            name: tokens.get(2).cloned(),
                            options: Vec::new(),
                        });
                    }
                }
                "option" | "list" => {
                    if tokens.len() >= 2 {
                        if let Some(section) = package.sections.last_mut() {
                            let value = if tokens.len() > 2 {
                                tokens[2..].join(" ")
                            } else {
                                String::new()
                            };
                            section.options.push((tokens[1].clone(), value));
                        }
                    }
                }
                _ => {}
            }
        }
        package
    }

    /// Named section lookup (`uci_lookup_section(ctx, package, name)`).
    pub fn section_by_name(&self, name: &str) -> Option<&Section> {
        self.sections
            .iter()
            .find(|section| section.name.as_deref() == Some(name))
    }
}

/// Split one UCI line into tokens, honouring single quotes, double quotes and
/// backslash escapes. Adjacent segments concatenate (`'a'\''b'` -> `a'b`).
fn tokenize(line: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = line.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
        if index >= chars.len() {
            break;
        }
        let mut token = String::new();
        while index < chars.len() && !chars[index].is_whitespace() {
            match chars[index] {
                '\'' => {
                    index += 1;
                    while index < chars.len() && chars[index] != '\'' {
                        token.push(chars[index]);
                        index += 1;
                    }
                    if index < chars.len() {
                        index += 1;
                    }
                }
                '"' => {
                    index += 1;
                    while index < chars.len() && chars[index] != '"' {
                        if chars[index] == '\\' && index + 1 < chars.len() {
                            index += 1;
                        }
                        token.push(chars[index]);
                        index += 1;
                    }
                    if index < chars.len() {
                        index += 1;
                    }
                }
                '\\' => {
                    if index + 1 < chars.len() {
                        token.push(chars[index + 1]);
                        index += 2;
                    } else {
                        index += 1;
                    }
                }
                character => {
                    token.push(character);
                    index += 1;
                }
            }
        }
        tokens.push(token);
    }
    Some(tokens)
}

/// The `pon` section of `/etc/config/pon` plus the optional factory fallback.
#[derive(Clone, Debug)]
pub struct PonConfig {
    user: Section,
    factory: Option<Section>,
}

impl PonConfig {
    /// Load `<directory>/pon` with the default factory directory.
    pub fn load(directory: &str) -> Result<PonConfig, i32> {
        Self::load_from(directory, FACTORY_CONFIG_DIR)
    }

    /// Load `<directory>/pon` with an explicit factory directory.
    pub fn load_from(directory: &str, factory_directory: &str) -> Result<PonConfig, i32> {
        let factory = std::fs::read_to_string(Path::new(factory_directory).join("pon_factory"))
            .ok()
            .and_then(|text| {
                Package::parse(&text)
                    .section_by_name("pon")
                    .cloned()
            });
        let Ok(text) = std::fs::read_to_string(Path::new(directory).join("pon")) else {
            return Err(-errno::ENOENT);
        };
        let package = Package::parse(&text);
        let Some(user) = package.section_by_name("pon") else {
            return Err(-errno::ENOENT);
        };
        Ok(PonConfig {
            user: user.clone(),
            factory,
        })
    }

    /// Build a configuration from already-parsed sections (test helper).
    pub fn from_sections(user: Section, factory: Option<Section>) -> PonConfig {
        PonConfig { user, factory }
    }

    /// `pon_config_option()`: non-empty user value, else the factory value.
    pub fn option(&self, key: &str) -> Option<&str> {
        if let Some(value) = self.user.option(key) {
            if !value.is_empty() {
                return Some(value);
            }
        }
        self.factory.as_ref().and_then(|section| section.option(key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_sections_and_quoted_options() {
        let text = "config pon 'pon'\n\toption loid '0012345678'\n\toption vendor_id 'TEST'\n\
                    \toption empty ''\n\toption novalue\n\toption quoted 'it'\\''s'\n";
        let package = Package::parse(text);
        let section = package.section_by_name("pon").expect("named section");
        assert_eq!(section.kind, "pon");
        assert_eq!(section.option("loid"), Some("0012345678"));
        assert_eq!(section.option("vendor_id"), Some("TEST"));
        assert_eq!(section.option("empty"), Some(""));
        assert_eq!(section.option("novalue"), Some(""));
        assert_eq!(section.option("quoted"), Some("it's"));
        assert_eq!(section.option("missing"), None);
    }

    #[test]
    fn ignores_comments_and_anonymous_sections() {
        let text = "# comment\nconfig pon\n\toption loid 'anon'\nconfig pon 'pon'\n\toption loid 'named'\n";
        let package = Package::parse(text);
        assert_eq!(package.sections.len(), 2);
        assert_eq!(
            package.section_by_name("pon").unwrap().option("loid"),
            Some("named")
        );
    }

    #[test]
    fn user_option_prefers_non_empty_and_falls_back_to_factory() {
        let user = Package::parse(
            "config pon 'pon'\n\toption loid 'user'\n\toption equipment_id ''\n\toption vendor_id\n",
        )
        .section_by_name("pon")
        .unwrap()
        .clone();
        let factory = Package::parse(
            "config pon 'pon'\n\toption loid 'factory'\n\toption equipment_id 'TYFZA1'\n\toption vendor_id 'FACT'\n",
        )
        .section_by_name("pon")
        .unwrap()
        .clone();
        let config = PonConfig::from_sections(user, Some(factory));
        assert_eq!(config.option("loid"), Some("user"));
        assert_eq!(config.option("equipment_id"), Some("TYFZA1"));
        assert_eq!(config.option("vendor_id"), Some("FACT"));
        assert_eq!(config.option("missing"), None);
    }

    #[test]
    fn missing_package_or_section_is_enoent() {
        let directory = std::env::temp_dir().join(format!("tyfza1-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        assert_eq!(PonConfig::load_from(directory.to_str().unwrap(), "/nonexistent").err(), Some(-errno::ENOENT));
        std::fs::write(directory.join("pon"), "config pon 'other'\n\toption loid 'x'\n").unwrap();
        assert_eq!(PonConfig::load_from(directory.to_str().unwrap(), "/nonexistent").err(), Some(-errno::ENOENT));
        std::fs::write(directory.join("pon"), "config pon 'pon'\n\toption loid 'x'\n").unwrap();
        let config = PonConfig::load_from(directory.to_str().unwrap(), "/nonexistent").unwrap();
        assert_eq!(config.option("loid"), Some("x"));
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn default_config_matches_factory_layout() {
        // Same file layout the factory importer writes and the daemons read.
        let directory = std::env::temp_dir().join(format!("tyfza1-config-factory-{}", std::process::id()));
        let factory_directory = directory.join("factory");
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&factory_directory).unwrap();
        std::fs::write(
            factory_directory.join("pon_factory"),
            "config pon 'pon'\n\toption mode 'epon-d10g'\n\toption onu_mac '02:11:22:33:44:55'\n",
        )
        .unwrap();
        std::fs::write(directory.join("pon"), "config pon 'pon'\n\toption mode 'xgpon'\n").unwrap();
        let config = PonConfig::load_from(
            directory.to_str().unwrap(),
            factory_directory.to_str().unwrap(),
        )
        .unwrap();
        assert_eq!(config.option("mode"), Some("xgpon"));
        assert_eq!(config.option("onu_mac"), Some("02:11:22:33:44:55"));
        let _ = std::fs::remove_dir_all(&directory);
    }
}
