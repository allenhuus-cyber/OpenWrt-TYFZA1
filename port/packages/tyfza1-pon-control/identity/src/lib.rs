// SPDX-License-Identifier: GPL-2.0-or-later
//! Apply the selected ITU protocol's identity to its native MAC interface.
//!
//! Direct port of the former `pon-identity.c`: decode the configured serial
//! number (`VVVVXXXXXXXX` or 16 hex digits) and the protocol-specific password
//! (10-byte PLOAM password or 36-byte XG-PON registration ID) into the fixed
//! `gpon_identity` / `xgpon_identity` buffer.

use tyfza1_config::PonConfig;
use tyfza1_support::errno;

fn hex_digit(value: u8) -> i32 {
    match value {
        b'0'..=b'9' => (value - b'0') as i32,
        b'a'..=b'f' => (value - b'a' + 10) as i32,
        b'A'..=b'F' => (value - b'A' + 10) as i32,
        _ => -1,
    }
}

/// Decode `VVVVXXXXXXXX` (4 ASCII vendor bytes + 4 hex bytes) or 16 hex digits.
pub fn serial_decode(text: &str, output: &mut [u8; 8]) -> Result<(), i32> {
    let bytes = text.as_bytes();
    let length = bytes.len();
    if length != 12 && length != 16 {
        return Err(-errno::EINVAL);
    }
    let offset = if length == 12 { 4 } else { 0 };
    if offset != 0 {
        for &byte in &bytes[..offset] {
            if !(0x20..=0x7e).contains(&byte) {
                return Err(-errno::EINVAL);
            }
        }
        output[..offset].copy_from_slice(&bytes[..offset]);
    }
    for index in offset..8usize {
        let high = hex_digit(bytes[offset + (index - offset) * 2]);
        let low = hex_digit(bytes[offset + (index - offset) * 2 + 1]);
        if high < 0 || low < 0 {
            return Err(-errno::EINVAL);
        }
        output[index] = (high * 16 + low) as u8;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareError {
    /// Serial number missing or not `VVVVXXXXXXXX` / 16 hex digits.
    Serial,
    /// Authentication value longer than the protocol field (10 or 36 bytes).
    PasswordTooLong(usize),
}

/// Build the identity buffer written to `gpon_identity` or `xgpon_identity`.
///
/// Returns `8 + password_size` bytes: the decoded serial followed by the
/// NUL-padded PLOAM password (EPON/GPON, 10 bytes) or registration ID
/// (XG-PON/XGS-PON, 36 bytes).
pub fn prepare_identity(config: &PonConfig) -> Result<Vec<u8>, PrepareError> {
    let serial = config.option("serial_number");
    let mode = config.option("mode");
    let (password_size, password) = match mode {
        Some("xgpon") | Some("xgspon") => (36usize, config.option("registration_id")),
        _ => (10usize, config.option("ploam_password")),
    };
    let mut identity = [0u8; 8];
    match serial {
        Some(text) if serial_decode(text, &mut identity).is_ok() => {}
        _ => return Err(PrepareError::Serial),
    }
    let password = password.unwrap_or("");
    if password.len() > password_size {
        return Err(PrepareError::PasswordTooLong(password_size));
    }
    let mut payload = vec![0u8; 8 + password_size];
    payload[..8].copy_from_slice(&identity);
    payload[8..8 + password.len()].copy_from_slice(password.as_bytes());
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(text: &str) -> PonConfig {
        let user = tyfza1_config::Package::parse(text)
            .section_by_name("pon")
            .expect("named section")
            .clone();
        PonConfig::from_sections(user, None)
    }

    #[test]
    fn decodes_vendor_prefixed_and_pure_hex_serials() {
        let mut output = [0u8; 8];
        assert_eq!(serial_decode("TEST12345678", &mut output), Ok(()));
        assert_eq!(&output, b"TEST\x12\x34\x56\x78");
        let mut output = [0u8; 8];
        assert_eq!(serial_decode("0211223344556677", &mut output), Ok(()));
        assert_eq!(&output, &[0x02, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77]);
    }

    #[test]
    fn rejects_bad_lengths_characters_and_non_printable_prefix() {
        let mut output = [0u8; 8];
        for bad in ["", "TEST1234567", "TEST123456789", "TEST1234567g", "TE\x0112345678", "00000000000000000"] {
            assert_eq!(serial_decode(bad, &mut output), Err(-errno::EINVAL), "{bad:?}");
        }
    }

    #[test]
    fn builds_gpon_and_xgpon_payloads() {
        let gpon = config(
            "config pon 'pon'\n\toption mode 'gpon'\n\toption serial_number 'TEST12345678'\n\toption ploam_password 'test-pass'\n",
        );
        let payload = prepare_identity(&gpon).unwrap();
        assert_eq!(payload.len(), 18);
        assert_eq!(&payload[..8], b"TEST\x12\x34\x56\x78");
        assert_eq!(&payload[8..], b"test-pass\0");
        for mode in ["xgpon", "xgspon"] {
            let itu = config(&format!(
                "config pon 'pon'\n\toption mode '{mode}'\n\toption serial_number 'TEST12345678'\n\toption registration_id 'reg-id'\n"
            ));
            let payload = prepare_identity(&itu).unwrap();
            assert_eq!(payload.len(), 44);
            assert_eq!(&payload[8..14], b"reg-id");
            assert!(payload[14..].iter().all(|&byte| byte == 0));
        }
        // EPON uses the same 10-byte PLOAM password field as GPON.
        let epon = config(
            "config pon 'pon'\n\toption mode 'epon-d10g'\n\toption serial_number 'TEST12345678'\n\toption ploam_password 'pw'\n",
        );
        let payload = prepare_identity(&epon).unwrap();
        assert_eq!(payload.len(), 18);
        assert_eq!(&payload[8..10], b"pw");
    }

    #[test]
    fn reports_missing_serial_and_oversized_passwords() {
        let missing = config("config pon 'pon'\n\toption mode 'gpon'\n");
        assert_eq!(prepare_identity(&missing), Err(PrepareError::Serial));
        let invalid = config("config pon 'pon'\n\toption serial_number 'BAD'\n");
        assert_eq!(prepare_identity(&invalid), Err(PrepareError::Serial));
        let long = config(
            "config pon 'pon'\n\toption mode 'gpon'\n\toption serial_number 'TEST12345678'\n\toption ploam_password '0123456789A'\n",
        );
        assert_eq!(prepare_identity(&long), Err(PrepareError::PasswordTooLong(10)));
        let long_xgpon = config(
            "config pon 'pon'\n\toption mode 'xgpon'\n\toption serial_number 'TEST12345678'\n\toption registration_id '0123456789012345678901234567890123456X'\n",
        );
        assert_eq!(prepare_identity(&long_xgpon), Err(PrepareError::PasswordTooLong(36)));
    }
}
