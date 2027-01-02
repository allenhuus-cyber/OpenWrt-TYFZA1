// SPDX-License-Identifier: GPL-2.0-or-later
//! Native OpenWrt EPON OAM daemon support library.
//!
//! Ports the non-socket parts of the former `pon-oamd.c`: UCI identity
//! loading for CTC LOID authentication, the MPCP registration reader and the
//! `/var/run/pon-oam/llid-N.json` status document. The event loop lives in
//! `main.rs`.

use tyfza1_config::PonConfig;
use tyfza1_oam::{AuthState, OamSession, PON_OAM_FRAME_MAX};
use tyfza1_support::{errno, monotonic_ms, strerror, write_atomic};

/// Firmware version embedded at build time (`CONFIG_VERSION_NUMBER`).
pub const FIRMWARE_VERSION: &str = env!("TYFZA1_FIRMWARE_VERSION");

pub const DEFAULT_INTERFACE: &str = "pon-oam0";
pub const DEFAULT_CONFIG_DIR: &str = "/etc/config";
pub const DEFAULT_MPCP_STATUS: &str = "/sys/bus/platform/devices/4f5500000.pon/mpcp";
pub const DEFAULT_STATE_DIR: &str = "/var/run/pon-oam";

/// Parse `PON_FIRMWARE_VERSION` with the C `sscanf("%u.%u.%u")` contract.
pub fn parse_firmware_version(version: &str) -> Result<[u8; 3], i32> {
    let bytes = version.as_bytes();
    let mut values = [0u32; 3];
    let mut count = 0usize;
    let mut offset = 0usize;
    for (slot, value) in values.iter_mut().enumerate() {
        if slot > 0 {
            if offset >= bytes.len() || bytes[offset] != b'.' {
                break;
            }
            offset += 1;
        }
        while offset < bytes.len() && bytes[offset].is_ascii_whitespace() {
            offset += 1;
        }
        if offset < bytes.len() && bytes[offset] == b'+' {
            offset += 1;
        }
        let start = offset;
        while offset < bytes.len() && bytes[offset].is_ascii_digit() {
            offset += 1;
        }
        if offset == start {
            break;
        }
        let Ok(parsed) = version[start..offset].parse::<u32>() else {
            return Err(-errno::EINVAL);
        };
        *value = parsed;
        count += 1;
    }
    if count != 3 || values.iter().any(|value| *value > 255) {
        return Err(-errno::EINVAL);
    }
    Ok([values[0] as u8, values[1] as u8, values[2] as u8])
}

fn copy_option(config: &PonConfig, key: &str, destination: &mut [u8]) -> Result<(), i32> {
    let Some(value) = config.option(key) else {
        return Ok(());
    };
    if value.len() > destination.len() {
        return Err(-errno::E2BIG);
    }
    destination[..value.len()].copy_from_slice(value.as_bytes());
    Ok(())
}

/// Build the OAM identity from the `pon` UCI section and the firmware version.
pub fn identity_load(config: &PonConfig, firmware_version: &str) -> Result<tyfza1_oam::OamIdentity, i32> {
    let mut identity = tyfza1_oam::OamIdentity::default();
    identity.firmware = parse_firmware_version(firmware_version)?;
    copy_option(config, "loid", &mut identity.loid)?;
    copy_option(config, "loid_password", &mut identity.password)?;
    copy_option(config, "vendor_id", &mut identity.vendor)?;
    copy_option(config, "oam_model", &mut identity.model)?;
    copy_option(config, "equipment_id", &mut identity.equipment)?;
    copy_option(config, "hardware_version", &mut identity.hardware)?;
    copy_option(config, "software_version", &mut identity.software)?;
    identity.loid_configured = identity.loid[0] != 0;
    Ok(identity)
}

fn strnlen(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len())
}

/// `pon-oamd --check-config` output.
pub fn format_check_config(identity: &tyfza1_oam::OamIdentity) -> String {
    format!(
        "{{\"loid_configured\":{},\"loid_bytes\":{},\"password_bytes\":{},\"hardware_bytes\":{},\"software_bytes\":{}}}\n",
        identity.loid_configured,
        strnlen(&identity.loid),
        strnlen(&identity.password),
        strnlen(&identity.hardware),
        strnlen(&identity.software),
    )
}

/// Decoded MPCP status line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registered {
    pub online: bool,
    pub epoch: u64,
    pub holdover: bool,
}

/// Parse hexadecimal digits with C `strtoul(..., 16)` semantics.
fn parse_hex_unsigned(text: &str) -> (u64, usize) {
    let bytes = text.as_bytes();
    let mut offset = 0usize;
    while offset < bytes.len() && bytes[offset].is_ascii_whitespace() {
        offset += 1;
    }
    let mut negative = false;
    if offset < bytes.len() && (bytes[offset] == b'+' || bytes[offset] == b'-') {
        negative = bytes[offset] == b'-';
        offset += 1;
    }
    if offset + 1 < bytes.len()
        && bytes[offset] == b'0'
        && (bytes[offset + 1] == b'x' || bytes[offset + 1] == b'X')
        && offset + 2 < bytes.len()
        && bytes[offset + 2].is_ascii_hexdigit()
    {
        offset += 2;
    }
    let digits_start = offset;
    let mut value: u64 = 0;
    while offset < bytes.len() && bytes[offset].is_ascii_hexdigit() {
        let digit = match bytes[offset] {
            b'0'..=b'9' => bytes[offset] - b'0',
            b'a'..=b'f' => bytes[offset] - b'a' + 10,
            _ => bytes[offset] - b'A' + 10,
        };
        value = value.wrapping_mul(16).wrapping_add(digit as u64);
        offset += 1;
    }
    if offset == digits_start {
        return (0, 0);
    }
    if negative {
        value = 0u64.wrapping_sub(value);
    }
    (value, offset)
}

/// Parse the first line of the MPCP status attribute for one LLID.
///
/// `registered=`, `enabled=1`, `holdover=` and `epochs=` mirror the former
/// `registered()` helper, including `-EPROTO` when the bitmap or epoch entry
/// is missing.
pub fn parse_registered(text: &str, llid: u32) -> Result<Registered, i32> {
    let mut bitmap: u32 = 0;
    let mut enabled = false;
    let mut holdover = false;
    let mut epoch: u64 = 0;
    let mut have_bitmap = false;
    let mut have_epoch = false;
    for token in text
        .split(|character| character == ' ' || character == '\n')
        .filter(|token| !token.is_empty())
    {
        if let Some(rest) = token.strip_prefix("registered=") {
            let (value, consumed) = parse_hex_unsigned(rest);
            bitmap = value as u32;
            have_bitmap = consumed == rest.len();
        } else if token == "enabled=1" {
            enabled = true;
        } else if let Some(rest) = token.strip_prefix("holdover=") {
            let (value, _) = parse_hex_unsigned(rest);
            holdover = value & (1u64 << llid) != 0;
        } else if let Some(rest) = token.strip_prefix("epochs=") {
            let mut entry = rest;
            let mut index: u32 = 0;
            loop {
                let (value, consumed) = parse_hex_unsigned(entry);
                if consumed == 0 {
                    break;
                }
                let trailing = &entry[consumed..];
                if !trailing.is_empty() && !trailing.starts_with(',') {
                    break;
                }
                if index == llid {
                    epoch = value;
                    have_epoch = true;
                    break;
                }
                if !trailing.starts_with(',') {
                    break;
                }
                entry = &trailing[1..];
                index += 1;
            }
        }
    }
    if !have_bitmap || !have_epoch {
        return Err(-errno::EPROTO);
    }
    let online = enabled && (bitmap & (1u32 << llid)) != 0;
    Ok(Registered {
        online,
        epoch,
        holdover,
    })
}

/// `/var/run/pon-oam/llid-N.json` document.
#[allow(clippy::too_many_arguments)]
pub fn status_json(
    pid: i64,
    starttime: &str,
    updated_ms: u64,
    llid: u32,
    link_error: i32,
    online: bool,
    session: &OamSession,
    send_errors: u32,
    receive_errors: u32,
    loid_configured: bool,
    auth_result_ms: u64,
    management_error: i32,
) -> String {
    let boolean = |value: bool| if value { "true" } else { "false" };
    format!(
        "{{\"pid\":{pid},\"process_start\":\"{starttime}\",\"updated_ms\":{updated_ms},\"llid_index\":{llid},\"link_error\":{link_error},\"registered\":{},\"generation\":{},\"discovery_stable\":{},\"extension_selected\":{},\"loid_configured\":{},\"auth_state\":\"{}\",\"auth_failure\":{},\"auth_challenges\":{},\"auth_results\":{},\"auth_successes\":{},\"auth_failures\":{},\"last_auth_result_ms\":{auth_result_ms},\"rx_frames\":{},\"tx_frames\":{},\"send_errors\":{send_errors},\"receive_errors\":{receive_errors},\"management_error\":{management_error}}}\n",
        boolean(online),
        session.generation,
        boolean(session.local_echoed),
        boolean(session.extension_selected),
        boolean(loid_configured),
        session.auth.as_str(),
        session.auth_failure,
        session.auth_challenges,
        session.auth_results,
        session.auth_successes,
        session.auth_failures,
        session.rx_frames,
        session.tx_frames,
    )
}

/// Publish the status document atomically and return a negative errno on failure.
#[allow(clippy::too_many_arguments)]
pub fn publish_status(
    path: &str,
    starttime: &str,
    llid: u32,
    link_error: i32,
    online: bool,
    session: &OamSession,
    send_errors: u32,
    receive_errors: u32,
    loid_configured: bool,
    auth_result_ms: u64,
    management_error: i32,
) -> i32 {
    let content = status_json(
        std::process::id() as i64,
        starttime,
        monotonic_ms(),
        llid,
        link_error,
        online,
        session,
        send_errors,
        receive_errors,
        loid_configured,
        auth_result_ms,
        management_error,
    )
    .into_bytes();
    match write_atomic(path, &content) {
        Ok(()) => 0,
        Err(error) => error,
    }
}

/// Keeps the frame-size constant referenced by the daemon's status contract.
pub const FRAME_MAX: usize = PON_OAM_FRAME_MAX;

/// Human-readable auth state (used by debug logs on hosts without syslog).
pub fn auth_state_text(auth: AuthState) -> &'static str {
    match auth {
        AuthState::Waiting => "waiting",
        AuthState::Challenge => "challenge",
        AuthState::Accepted => "accepted",
        AuthState::Rejected => "rejected",
    }
}

/// Unused syslog text helper retained for error symmetry.
pub fn describe_error(error: i32) -> String {
    strerror(-error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session_fixture() -> OamSession {
        let mut session = OamSession::default();
        session.generation = 2;
        session.local_echoed = true;
        session.extension_selected = true;
        session.auth = AuthState::Accepted;
        session.auth_failure = 0;
        session.auth_challenges = 3;
        session.auth_results = 2;
        session.auth_successes = 2;
        session.auth_failures = 0;
        session.rx_frames = 9;
        session.tx_frames = 7;
        session
    }

    #[test]
    fn firmware_version_contract() {
        assert_eq!(parse_firmware_version("0.1.0"), Ok([0, 1, 0]));
        assert_eq!(parse_firmware_version("255.255.255"), Ok([255, 255, 255]));
        assert_eq!(parse_firmware_version("1.2.3-beta"), Ok([1, 2, 3]));
        assert_eq!(parse_firmware_version("1.2"), Err(-errno::EINVAL));
        assert_eq!(parse_firmware_version("1.2.256"), Err(-errno::EINVAL));
        assert_eq!(parse_firmware_version("a.b.c"), Err(-errno::EINVAL));
    }

    #[test]
    fn check_config_matches_daemon_output() {
        let mut identity = tyfza1_oam::OamIdentity {
            loid_configured: true,
            ..tyfza1_oam::OamIdentity::default()
        };
        identity.loid[..10].copy_from_slice(b"0012345678");
        identity.hardware[..10].copy_from_slice(b"HARDWARE-1");
        identity.software[..9].copy_from_slice(b"SOFTWARE2");
        assert_eq!(
            format_check_config(&identity),
            "{\"loid_configured\":true,\"loid_bytes\":10,\"password_bytes\":0,\"hardware_bytes\":10,\"software_bytes\":9}\n"
        );
        let empty = tyfza1_oam::OamIdentity::default();
        assert!(format_check_config(&empty)
            .starts_with("{\"loid_configured\":false,\"loid_bytes\":0,"));
    }

    #[test]
    fn registered_parses_mpcp_bitmap_holdover_and_epochs() {
        let base = "configured=1 enabled=1 registered=00000003 epochs=0000000000000001,0000000000000002\n";
        let zero = parse_registered(base, 0).unwrap();
        assert!(zero.online && zero.epoch == 1 && !zero.holdover);
        let one = parse_registered(base, 1).unwrap();
        assert!(one.online && one.epoch == 2 && !one.holdover);
        // Only two epoch entries exist: a third LLID is reported as malformed.
        assert_eq!(parse_registered(base, 2), Err(-errno::EPROTO));
        let hold = parse_registered("enabled=1 registered=00000002 holdover=00000002 epochs=1,5\n", 1).unwrap();
        assert!(hold.online && hold.holdover && hold.epoch == 5);
        let disabled = parse_registered("registered=00000001 epochs=1\n", 0).unwrap();
        assert!(!disabled.online);
        assert_eq!(parse_registered("enabled=1 epochs=1\n", 0), Err(-errno::EPROTO));
        assert_eq!(parse_registered("enabled=1 registered=00000001\n", 0), Err(-errno::EPROTO));
        assert_eq!(
            parse_registered("enabled=1 registered=0000000z epochs=1\n", 0),
            Err(-errno::EPROTO)
        );
        assert_eq!(
            parse_registered("enabled=1 registered=00000001 epochs=zz\n", 0),
            Err(-errno::EPROTO)
        );
        // Trailing comma pair and a single unparsable entry stop the scan.
        assert_eq!(
            parse_registered("enabled=1 registered=1 epochs=nothex,1\n", 1),
            Err(-errno::EPROTO)
        );
    }

    #[test]
    fn status_document_matches_luci_and_led_fields() {
        let session = session_fixture();
        let text = status_json(
            4242, "999", 5000, 1, 0, true, &session, 3, 4, true, 4800, -5,
        );
        assert_eq!(
            text,
            "{\"pid\":4242,\"process_start\":\"999\",\"updated_ms\":5000,\"llid_index\":1,\"link_error\":0,\"registered\":true,\"generation\":2,\"discovery_stable\":true,\"extension_selected\":true,\"loid_configured\":true,\"auth_state\":\"accepted\",\"auth_failure\":0,\"auth_challenges\":3,\"auth_results\":2,\"auth_successes\":2,\"auth_failures\":0,\"last_auth_result_ms\":4800,\"rx_frames\":9,\"tx_frames\":7,\"send_errors\":3,\"receive_errors\":4,\"management_error\":-5}\n"
        );
        let mut rejected = session;
        rejected.auth = AuthState::Rejected;
        rejected.auth_failure = 7;
        rejected.local_echoed = false;
        let text = status_json(1, "", 0, 0, -71, false, &rejected, 0, 0, false, 0, 0);
        assert!(text.contains("\"auth_state\":\"rejected\""));
        assert!(text.contains("\"discovery_stable\":false"));
        assert!(text.contains("\"registered\":false"));
        assert!(text.ends_with("\"management_error\":0}\n"));
    }

    #[test]
    fn status_writes_atomically_and_cleans_temporary() {
        let directory = std::env::temp_dir().join(format!("tyfza1-oamd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("llid-0.json");
        let mut session = OamSession::default();
        tyfza1_oam::reset(&mut session);
        let result = publish_status(
            path.to_str().unwrap(),
            "123",
            0,
            0,
            false,
            &session,
            0,
            0,
            false,
            0,
            0,
        );
        assert_eq!(result, 0);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"process_start\":\"123\""));
        assert!(text.contains("\"generation\":1"));
        assert!(text.ends_with("\n"));
        // The old C helper fails with -ENOENT when the directory is gone.
        let _ = std::fs::remove_dir_all(&directory);
        assert!(publish_status(path.to_str().unwrap(), "123", 0, 0, false, &session, 0, 0, false, 0, 0) < 0);
    }
}
