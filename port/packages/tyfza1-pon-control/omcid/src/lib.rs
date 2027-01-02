// SPDX-License-Identifier: GPL-2.0-only
//! OMCI transport support for the native RTL9617C ITU backend.
//!
//! This is a direct port of the former `pon-omcid.c`: UCI identity loading,
//! business-path programming (`itu_paths`), status publication
//! (`/var/run/pon-omci`) and the `data_path` snapshot parser. The socket event
//! loop lives in `main.rs`.

use std::io::Write;

use tyfza1_config::PonConfig;
use tyfza1_omci::Identity;
use tyfza1_support::{errno, strerror};

/// Firmware version embedded at build time (`CONFIG_VERSION_NUMBER`).
pub const FIRMWARE_VERSION: &str = env!("TYFZA1_FIRMWARE_VERSION");

/// Sysfs directory of the RTL9617C PON device (with trailing slash).
pub const PON_SYSFS: &str = "/sys/bus/platform/devices/4f5500000.pon/";

/// `RTL_ITU_CONFIG_WIRE_MAX` from `rtl9617c-pon-wire.h`:
/// `12 + 248 * 58 + 248 * 5 * (32 + 32 * 16) + 31 * 12`.
pub const PATH_BYTES: usize = 12 + 248 * (50 + 8) + 248 * 5 * (32 + 32 * 16) + 31 * 12;

/// Decode the eight `%2hhx` conversions from `active_serial_number`.
pub fn parse_serial(text: &str) -> Result<[u8; 8], i32> {
    let bytes = text.as_bytes();
    let mut offset = 0usize;
    let mut serial = [0u8; 8];
    for slot in &mut serial {
        while offset < bytes.len() && bytes[offset].is_ascii_whitespace() {
            offset += 1;
        }
        let mut value = 0u8;
        let mut digits = 0;
        while offset < bytes.len() && digits < 2 && bytes[offset].is_ascii_hexdigit() {
            let digit = match bytes[offset] {
                b'0'..=b'9' => bytes[offset] - b'0',
                b'a'..=b'f' => bytes[offset] - b'a' + 10,
                _ => bytes[offset] - b'A' + 10,
            };
            value = value * 16 + digit;
            offset += 1;
            digits += 1;
        }
        if digits == 0 {
            return Err(-errno::EINVAL);
        }
        *slot = value;
    }
    Ok(serial)
}

fn identity_field(
    config: &PonConfig,
    name: &str,
    default_value: &str,
    output: &mut [u8],
) -> Result<(), i32> {
    let value = config
        .option(name)
        .filter(|value| !value.is_empty())
        .unwrap_or(default_value);
    if value.len() > output.len() {
        eprintln!("OMCI identity: {name} exceeds {} bytes", output.len());
        return Err(-errno::E2BIG);
    }
    output[..value.len()].copy_from_slice(value.as_bytes());
    Ok(())
}

/// Load the OMCI identity from UCI plus `<sysfs>active_serial_number`.
pub fn load_identity(
    config_dir: &str,
    factory_dir: &str,
    sysfs: &str,
    firmware_version: &str,
) -> Result<Identity, i32> {
    let config = PonConfig::load_from(config_dir, factory_dir)?;
    let mut identity = Identity::default();
    identity.omcc_version = 0xb0;
    if let Some(version) = config.option("omcc_version") {
        if !version.is_empty() {
            if version == "0x86" {
                identity.omcc_version = 0x86;
            } else if version != "0xb0" {
                return Err(-errno::EINVAL);
            }
        }
    }
    let disable_security = config.option("disable_enhanced_security").unwrap_or("");
    if !disable_security.is_empty() && disable_security != "0" && disable_security != "1" {
        return Err(-errno::EINVAL);
    }
    identity.disable_enhanced_security = u8::from(disable_security == "1");
    let serial_text = std::fs::read_to_string(format!("{sysfs}active_serial_number"))
        .map_err(|error| -error.raw_os_error().unwrap_or(errno::EIO))?;
    identity.serial = parse_serial(&serial_text)?;
    identity_field(&config, "equipment_id", "TYFZA1", &mut identity.equipment)?;
    identity_field(&config, "hardware_version", "RTL9617C", &mut identity.hardware)?;
    identity_field(&config, "software_version", firmware_version, &mut identity.software)?;
    identity_field(&config, "loid", "", &mut identity.loid)?;
    identity_field(&config, "loid_password", "", &mut identity.password)?;
    identity_field(&config, "operator_id", "CTC", &mut identity.operator)?;
    if let Some(psk) = config.option("omci_psk") {
        if !psk.is_empty() {
            if psk.len() != 32 || !psk.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(-errno::EINVAL);
            }
            for index in 0..16 {
                identity.psk[index] = u8::from_str_radix(&psk[index * 2..index * 2 + 2], 16)
                    .map_err(|_| -errno::EINVAL)?;
            }
            identity.has_psk = 1;
        }
    }
    Ok(identity)
}

/// Scanner for the fixed `fscanf` formats used by the `data_path` attribute.
struct Scanner<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Scanner {
            bytes: text.as_bytes(),
            offset: 0,
        }
    }

    fn literal(&mut self, literal: &str) -> bool {
        if self.bytes[self.offset..].starts_with(literal.as_bytes()) {
            self.offset += literal.len();
            true
        } else {
            false
        }
    }

    /// Format whitespace matches any amount of input whitespace (including none).
    fn skip_space(&mut self) {
        while self.offset < self.bytes.len() && self.bytes[self.offset].is_ascii_whitespace() {
            self.offset += 1;
        }
    }

    fn number(&mut self) -> Option<i128> {
        self.skip_space();
        let start = self.offset;
        if self.offset < self.bytes.len()
            && (self.bytes[self.offset] == b'-' || self.bytes[self.offset] == b'+')
        {
            self.offset += 1;
        }
        let digits_start = self.offset;
        while self.offset < self.bytes.len() && self.bytes[self.offset].is_ascii_digit() {
            self.offset += 1;
        }
        if self.offset == digits_start {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.offset])
            .ok()?
            .parse::<i128>()
            .ok()
    }
}

/// Parse `data_path`: `configured=%u error=%d epoch=%llu paths=%u session=%llu`.
///
/// Returns `(configured, session)`, or `None` when the format does not match.
pub fn parse_data_path(text: &str) -> Option<(u32, u64)> {
    let mut scanner = Scanner::new(text);
    if !scanner.literal("configured=") {
        return None;
    }
    let configured = scanner.number()?;
    scanner.skip_space();
    if !scanner.literal("error=") {
        return None;
    }
    scanner.number()?;
    scanner.skip_space();
    if !scanner.literal("epoch=") {
        return None;
    }
    scanner.number()?;
    scanner.skip_space();
    if !scanner.literal("paths=") {
        return None;
    }
    scanner.number()?;
    scanner.skip_space();
    if !scanner.literal("session=") {
        return None;
    }
    let session = scanner.number()?;
    Some((configured as u32, session as u64))
}

/// Read `<sysfs>data_path`; `(0, 0)` when missing or malformed.
pub fn read_data_path(sysfs: &str) -> (u32, u64) {
    match std::fs::read_to_string(format!("{sysfs}data_path")) {
        Ok(text) => parse_data_path(&text).unwrap_or((0, 0)),
        Err(_) => (0, 0),
    }
}

/// Read the session epoch, keeping the caller's value when unreadable.
pub fn read_session(sysfs: &str) -> Option<u64> {
    let text = std::fs::read_to_string(format!("{sysfs}data_path")).ok()?;
    parse_data_path(&text).map(|(_, session)| session)
}

/// Write a sysfs attribute (`open(O_WRONLY|O_CLOEXEC)` + full write loop).
pub fn put_file(path: &str, data: &[u8]) -> i32 {
    let mut file = match std::fs::OpenOptions::new().write(true).open(path) {
        Ok(file) => file,
        Err(error) => return -error.raw_os_error().unwrap_or(errno::EIO),
    };
    let mut offset = 0usize;
    while offset < data.len() {
        match file.write(&data[offset..]) {
            Ok(0) => return -errno::EIO,
            Ok(written) => offset += written,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return -error.raw_os_error().unwrap_or(errno::EIO),
        }
    }
    0
}

/// Last business-path snapshot accepted by the hardware.
pub struct OmciBusiness {
    pub applied: Vec<u8>,
    pub length: usize,
    pub error: i32,
}

impl OmciBusiness {
    pub fn new() -> OmciBusiness {
        OmciBusiness {
            applied: vec![0u8; PATH_BYTES],
            length: 0,
            error: 0,
        }
    }
}

/// Program `itu_paths` when the graph changed or the driver lost the mapping.
pub fn apply_paths(business: &mut OmciBusiness, paths: &[u8], sysfs: &str) -> i32 {
    if paths.len() > business.applied.len() {
        return -errno::ENOSPC;
    }
    let (ready, _session) = read_data_path(sysfs);
    let mut result = 0;
    let same = paths.len() == business.length
        && business.applied[..paths.len()] == *paths;
    let has_identifiers = paths.len() > 3 && (paths[2] != 0 || paths[3] != 0);
    if !same || (has_identifiers && ready == 0) {
        result = put_file(&format!("{sysfs}itu_paths"), paths);
        if result == 0 {
            business.applied[..paths.len()].copy_from_slice(paths);
            business.length = paths.len();
        } else if result != -errno::EAGAIN {
            eprintln!("OMCI business mapping: {}", strerror(-result));
        }
    }
    business.error = result;
    result
}

/// `/var/run/pon-omci` payload.
#[allow(clippy::too_many_arguments)]
pub fn format_status(
    pid: i64,
    starttime: &str,
    updated_ms: u64,
    received: u64,
    transmitted: u64,
    invalid: u64,
    business: &OmciBusiness,
    session: u64,
    auth: u32,
) -> String {
    let paths = if business.length >= 12 {
        business.applied[2] as u32 | (business.applied[3] as u32) << 8
    } else {
        0
    };
    format!(
        "pid={pid} process_start={starttime} updated_ms={updated_ms} rx={received} tx={transmitted} invalid={invalid} paths={paths} error={} session={session} auth={auth}\n",
        business.error
    )
}

/// Write the status file via `path.<pid>` + rename.
#[cfg(target_os = "linux")]
#[allow(clippy::too_many_arguments)]
pub fn publish_status(
    path: &str,
    starttime: &str,
    received: u64,
    transmitted: u64,
    invalid: u64,
    business: &OmciBusiness,
    session: u64,
    auth: u32,
) -> i32 {
    let content = format_status(
        std::process::id() as i64,
        starttime,
        tyfza1_support::boottime_ms(),
        received,
        transmitted,
        invalid,
        business,
        session,
        auth,
    );
    match tyfza1_support::write_atomic(path, content.as_bytes()) {
        Ok(()) => 0,
        Err(error) => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_directory(name: &str) -> String {
        let directory = std::env::temp_dir().join(format!(
            "tyfza1-omcid-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        directory.to_string_lossy().replace('\\', "/")
    }

    struct Fixture {
        root: String,
        config: String,
        sysfs: String,
    }

    impl Fixture {
        fn new(name: &str, config_text: &str) -> Fixture {
            let root = temp_directory(name);
            let config = format!("{root}/config");
            let sysfs = format!("{root}/sysfs/");
            std::fs::create_dir_all(&config).unwrap();
            std::fs::create_dir_all(&sysfs).unwrap();
            std::fs::write(format!("{config}/pon"), config_text).unwrap();
            std::fs::write(format!("{sysfs}active_serial_number"), "5445535401020304\n").unwrap();
            Fixture {
                root,
                config,
                sysfs,
            }
        }

        fn load(&self, firmware: &str) -> Result<Identity, i32> {
            load_identity(&self.config, &format!("{}/factory", self.root), &self.sysfs, firmware)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn omci_compatibility_defaults_independent_switches_c_rust_layout() {
        let versions = [None, Some(""), Some("0xb0"), Some("0x86")];
        let flags = [None, Some(""), Some("0"), Some("1")];
        for version in versions {
            for flag in flags {
                let mut config = String::from("config pon 'pon'\n");
                if let Some(value) = version {
                    config.push_str(&format!("\toption omcc_version '{value}'\n"));
                }
                if let Some(value) = flag {
                    config.push_str(&format!("\toption disable_enhanced_security '{value}'\n"));
                }
                let fixture = Fixture::new("compat", &config);
                let identity = fixture.load("0.1.0").expect("load identity");
                assert_eq!(identity.omcc_version, if version == Some("0x86") { 0x86 } else { 0xb0 });
                assert_eq!(identity.disable_enhanced_security, u8::from(flag == Some("1")));
                assert_eq!(&identity.serial, b"TEST\x01\x02\x03\x04");
                assert_eq!(&identity.equipment[..6], b"TYFZA1");
                assert_eq!(&identity.hardware[..8], b"RTL9617C");
                assert_eq!(&identity.software[..5], b"0.1.0");
                assert_eq!(&identity.operator[..3], b"CTC");
            }
        }
        // Zeroed identity still loads defaults with version 0xb0.
        let fixture = Fixture::new("compat-default", "config pon 'pon'\n");
        let identity = fixture.load("0.1.0").unwrap();
        assert_eq!(identity.omcc_version, 0xb0);
    }

    #[test]
    fn omci_compatibility_rejects_invalid_switches_and_oversized_fields() {
        let invalid = ["134", "0x96", "0x100", "-1", "0x86junk", "0XB0"];
        for value in invalid {
            let config = format!("config pon 'pon'\n\toption omcc_version '{value}'\n");
            let fixture = Fixture::new("invalid-version", &config);
            assert_eq!(fixture.load("0.1.0").err(), Some(-errno::EINVAL), "version {value}");
        }
        for value in invalid {
            let config = format!("config pon 'pon'\n\toption disable_enhanced_security '{value}'\n");
            let fixture = Fixture::new("invalid-flag", &config);
            assert_eq!(fixture.load("0.1.0").err(), Some(-errno::EINVAL), "flag {value}");
        }
        let exact = "x".repeat(24);
        let config = format!("config pon 'pon'\n\toption loid '{exact}'\n");
        let fixture = Fixture::new("loid-exact", &config);
        let identity = fixture.load("0.1.0").unwrap();
        assert_eq!(&identity.loid[..], exact.as_bytes());
        let overlong = "x".repeat(25);
        let config = format!("config pon 'pon'\n\toption loid '{overlong}'\n");
        let fixture = Fixture::new("loid-overlong", &config);
        assert_eq!(fixture.load("0.1.0").err(), Some(-errno::E2BIG));
    }

    #[test]
    fn omci_psk_requires_thirty_two_hex_digits() {
        let psk = "00112233445566778899aabbccddeeff";
        let config = format!("config pon 'pon'\n\toption omci_psk '{psk}'\n");
        let fixture = Fixture::new("psk", &config);
        let identity = fixture.load("0.1.0").unwrap();
        assert_eq!(identity.has_psk, 1);
        assert_eq!(&identity.psk[..4], &[0x00, 0x11, 0x22, 0x33]);
        for bad in ["abc", "00112233445566778899aabbccddeefg", "00112233445566778899aabbccddeeff0"] {
            let config = format!("config pon 'pon'\n\toption omci_psk '{bad}'\n");
            let fixture = Fixture::new("psk-bad", &config);
            assert_eq!(fixture.load("0.1.0").err(), Some(-errno::EINVAL), "psk {bad}");
        }
    }

    #[test]
    fn data_path_parser_matches_kernel_format() {
        assert_eq!(
            parse_data_path("configured=1 error=0 epoch=7 paths=2 session=9\n"),
            Some((1, 9))
        );
        assert_eq!(
            parse_data_path("configured=4 error=-5 epoch=18446744073709551615 paths=3 session=12"),
            Some((4, 12))
        );
        assert_eq!(parse_data_path("garbage"), None);
        assert_eq!(parse_data_path("configured=1 error=0 epoch=7 paths=2"), None);
        assert_eq!(read_data_path("/nonexistent/"), (0, 0));
        assert_eq!(read_session("/nonexistent/"), None);
    }

    #[test]
    fn apply_paths_programs_only_on_change_or_lost_mapping() {
        let sysfs = format!("{}/", temp_directory("apply"));
        std::fs::write(format!("{sysfs}itu_paths"), b"").unwrap();
        std::fs::write(
            format!("{sysfs}data_path"),
            "configured=0 error=0 epoch=3 paths=0 session=7\n",
        )
        .unwrap();
        let mut business = OmciBusiness::new();
        let paths: [u8; 12] = [4, 0, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0];
        assert_eq!(apply_paths(&mut business, &paths, &sysfs), 0);
        assert_eq!(business.length, 12);
        assert_eq!(business.error, 0);
        assert_eq!(std::fs::read(format!("{sysfs}itu_paths")).unwrap(), paths);
        // Same graph with zero path identifiers is not rewritten.
        std::fs::remove_file(format!("{sysfs}itu_paths")).unwrap();
        assert_eq!(apply_paths(&mut business, &paths, &sysfs), 0);
        // A graph with identifiers must be re-sent when the driver reports not ready.
        let mut changed = paths;
        changed[3] = 1;
        assert_eq!(apply_paths(&mut business, &changed, &sysfs), -errno::ENOENT);
        assert_eq!(business.error, -errno::ENOENT);
        std::fs::write(format!("{sysfs}itu_paths"), b"").unwrap();
        assert_eq!(apply_paths(&mut business, &changed, &sysfs), 0);
        assert_eq!(business.length, 12);
        assert_eq!(std::fs::read(format!("{sysfs}itu_paths")).unwrap(), changed);
        assert_eq!(
            apply_paths(&mut business, &vec![0u8; PATH_BYTES + 1], &sysfs),
            -errno::ENOSPC
        );
        let _ = std::fs::remove_dir_all(&sysfs);
    }

    #[test]
    fn status_line_matches_rpcd_and_led_consumers() {
        let mut business = OmciBusiness::new();
        business.length = 12;
        business.applied[2] = 3;
        business.applied[3] = 1;
        business.error = -5;
        let text = format_status(1234, "999", 5000, 11, 12, 2, &business, 7, 1);
        assert_eq!(
            text,
            "pid=1234 process_start=999 updated_ms=5000 rx=11 tx=12 invalid=2 paths=259 error=-5 session=7 auth=1\n"
        );
        let empty = OmciBusiness::new();
        let text = format_status(1, "", 0, 0, 0, 0, &empty, 0, 0);
        assert!(text.starts_with("pid=1 process_start= updated_ms=0 rx=0 tx=0 invalid=0 paths=0 error=0 session=0 auth=0\n"));
    }

    #[test]
    fn serial_parser_accepts_pairs_and_whitespace() {
        assert_eq!(parse_serial("5445535401020304\n").unwrap(), *b"TEST\x01\x02\x03\x04");
        assert_eq!(parse_serial(" 54 45 53 54 01 02 03 04").unwrap(), *b"TEST\x01\x02\x03\x04");
        assert_eq!(parse_serial("54455354010203"), Err(-errno::EINVAL));
        // `%2hhx` stops after the single valid digit: "0g" reads 0x00.
        assert_eq!(parse_serial("544553540102030g").unwrap(), *b"TEST\x01\x02\x03\x00");
        assert_eq!(parse_serial("544553540102zz03"), Err(-errno::EINVAL));
    }
}
