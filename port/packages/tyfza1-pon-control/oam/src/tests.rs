// SPDX-License-Identifier: GPL-2.0-or-later
//! Host-side regression tests ported from the former C harnesses
//! (`test_oam_control.c`, `test_oam_openwrt_scope.c`,
//! `test_epon_key_exchange.c`, `test_pon_fec.c` and the backend section of
//! `tools/check_epon_management.py`).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::backend::{Entropy, EthtoolCmd, FecDevice, Network, PonBackend, AUTONEG_ENABLE, DUPLEX_FULL};
use crate::protocol::*;
use tyfza1_support::errno;

const MAX: usize = PON_OAM_FRAME_MAX;

fn message(frame: &mut [u8; MAX], payload: &[u8]) {
    frame.fill(0);
    frame[12] = 0x88;
    frame[13] = 9;
    frame[14] = 3;
    frame[17] = 0xfe;
    frame[18..18 + payload.len()].copy_from_slice(payload);
}

fn req_with<'a>(branch: u8, leaf: u16, object: &'a [u8]) -> OamRequest<'a> {
    OamRequest {
        version: 0,
        branch,
        leaf,
        object: Some(object),
        parameters: None,
    }
}

fn test_identity() -> OamIdentity {
    let mut identity = OamIdentity {
        loid_configured: true,
        ..OamIdentity::default()
    };
    identity.mac.copy_from_slice(&[0x02, 0x11, 0x22, 0x33, 0x44, 0x55]);
    identity.loid[..10].copy_from_slice(b"0012345678");
    identity.vendor.copy_from_slice(b"TEST");
    identity.model.copy_from_slice(b"FZA1");
    identity.hardware[..11].copy_from_slice(b"HW-test-123");
    identity.software[..11].copy_from_slice(b"SW-test-456");
    identity.equipment[..6].copy_from_slice(b"TYFZA1");
    identity.firmware = [1, 2, 3];
    identity
}

fn test_set_selectors(session: &OamSession, identity: &OamIdentity) {
    let mut selected = session.clone();
    let mut frame = [0u8; MAX];
    let mut reply = [0u8; MAX];
    // Two port instances and both selector widths, followed by Set variables.
    let request: &[u8] = &[
        0x11, 0x11, 0x11, 3, 0x37, 0, 1, 4, 1, 0, 0, 7, 0xc7, 0, 0x25, 1, 2, 0x36, 0, 1, 1, 3, 0xc7,
        0, 0x13, 2, 0, 0xe3, 0,
    ];
    let response: &[u8] = &[
        0x11, 0x11, 0x11, 4, 0x37, 0, 1, 4, 1, 0, 0, 7, 0xc7, 0, 0x25, 0x87, 0x36, 0, 1, 1, 3, 0xc7,
        0, 0x13, 0x87, 0,
    ];
    message(&mut frame, request);
    assert_eq!(
        receive(&mut selected, identity, &frame[..60], &mut reply, None),
        60
    );
    assert_eq!(&reply[18..18 + response.len()], response);
    frame[25] = 3; // 0x37 needs its four-byte instance width.
    assert_eq!(
        receive(&mut selected, identity, &frame[..60], &mut reply, None),
        -errno::EPROTO
    );
    message(&mut frame, request);
    assert_eq!(
        receive(&mut selected, identity, &frame[..29], &mut reply, None),
        -errno::EPROTO
    );
    frame[22] = 0x36;
    frame[25] = 1;
    assert_eq!(
        receive(&mut selected, identity, &frame[..26], &mut reply, None),
        -errno::EPROTO
    );
}

#[test]
fn oam_discovery_blank_password_loid_dynamic_versions_ctc_ouis_and_reset() {
    let identity = test_identity();
    let mut session = OamSession::default();
    let mut frame = [0u8; MAX];
    let mut reply = [0u8; MAX];
    let mut local = [0u8; 14];
    let challenge: &[u8] = &[0x11, 0x11, 0x11, 5, 1, 0, 1, 1];
    let auth_response: &[u8] = &[0x11, 0x11, 0x11, 5, 2, 0, 37, 1];
    let accepted: &[u8] = &[0x11, 0x11, 0x11, 5, 3, 0, 0];
    let rejected: &[u8] = &[0x11, 0x11, 0x11, 5, 4, 0, 1, 7];
    let get: &[u8] = &[0x11, 0x11, 0x11, 1, 0xc7, 0, 1, 0xc7, 0, 2, 0];

    reset(&mut session);
    assert_eq!(information(&mut session, &identity, &mut frame), 60);
    assert!(frame[17] == 0 && frame[18] == 1 && frame[19] == 16);
    assert!(frame[21] == 0 && frame[22] == 1 && frame[25] == 5 && frame[26] == 0xee);
    local.copy_from_slice(&frame[20..34]);
    information_sent(&mut session, &frame);
    // Peer Local first, then a genuine Remote echo of our transmitted TLV.
    frame[16] = 8;
    frame[21] = 2;
    frame[22] = 3;
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        PON_OAM_HANDLED
    );
    assert!(!session.local_echoed && flags(&session) == 0x28);
    frame[16] = 16;
    frame[34] = 2;
    frame[35] = 16;
    frame[36..50].copy_from_slice(&local);
    let extension: [u8; 13] = [
        0xfe, 0x0b, 0x11, 0x11, 0x11, 0x01, 0x30, 0x11, 0x11, 0x11, 0x30, 0, 0,
    ];
    frame[50..63].copy_from_slice(&extension);
    assert_eq!(
        receive(&mut session, &identity, &frame[..63], &mut reply, None),
        PON_OAM_HANDLED
    );
    assert!(session.local_echoed && flags(&session) == 0x50);
    test_set_selectors(&session, &identity);
    assert_eq!(information(&mut session, &identity, &mut reply), 63);
    assert_eq!(
        &reply[50..61],
        &[0xfe, 0x0b, 0x11, 0x11, 0x11, 0x01, 0, 0x11, 0x11, 0x11, 0x30]
    );
    // Blank password is a valid supplied value; encode all twelve zero bytes.
    message(&mut frame, challenge);
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        62
    );
    assert_eq!(&reply[18..26], auth_response);
    assert_eq!(&reply[26..40], &[0u8; 14]);
    assert_eq!(&reply[40..50], &identity.loid[..10]);
    for index in 50..62 {
        assert!(reply[index] == 0);
    }
    assert_eq!(session.auth, AuthState::Challenge);
    message(&mut frame, accepted);
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        PON_OAM_HANDLED
    );
    assert!(session.auth == AuthState::Accepted && session.auth_results == 1);

    // Live OLT: five advertised versions and revision1 -> revision0 after
    // authentication, with the stable flag and the same Remote echo.
    {
        let mut live = session.clone();
        let mut info = [0u8; MAX];
        information(&mut live, &identity, &mut info);
        info[20..34].copy_from_slice(&live.peer_local);
        info[21] ^= 1;
        info[16] = 0x50;
        info[34] = 2;
        info[35] = 16;
        info[36..50].copy_from_slice(&live.last_local);
        let advertised: [u8; 29] = [
            0xfe, 0x1b, 0x11, 0x11, 0x11, 0x01, 0x30, 0x11, 0x11, 0x11, 0x30, 0x11, 0x11, 0x11,
            0x21, 0x11, 0x11, 0x11, 0x20, 0x11, 0x11, 0x11, 0x13, 0x11, 0x11, 0x11, 0x01, 0, 0,
        ];
        info[50..79].copy_from_slice(&advertised);
        assert_eq!(
            receive(&mut live, &identity, &info[..79], &mut reply, None),
            PON_OAM_HANDLED
        );
        assert!(live.local_echoed && live.generation == session.generation);
        assert!(live.auth == AuthState::Accepted && live.auth_successes == 1);
        assert!(live.extension_advertised && live.extension_version == 0x30);
        assert_eq!(information(&mut live, &identity, &mut reply), 63);
        assert!(reply[51] == 11 && reply[60] == 0x30);
        info[51] = 26;
        assert_eq!(
            receive(&mut live, &identity, &info[..79], &mut reply, None),
            -errno::EPROTO
        );
    }

    // Invalid/ignored PDUs must remain distinct from validated peer activity.
    {
        let mut live = session.clone();
        message(&mut frame, accepted);
        for size in 18..22 {
            assert_eq!(
                receive(&mut live, &identity, &frame[..size], &mut reply, None),
                -errno::EMSGSIZE
            );
        }
        frame[17] = 2;
        assert_eq!(
            receive(&mut live, &identity, &frame[..60], &mut reply, None),
            PON_OAM_IGNORED
        );
        frame[17] = 0xfe;
        frame[18] = 0x12;
        assert_eq!(
            receive(&mut live, &identity, &frame[..60], &mut reply, None),
            PON_OAM_IGNORED
        );
        frame[18] = 0x11;
        frame[21] = 0x7f;
        assert_eq!(
            receive(&mut live, &identity, &frame[..60], &mut reply, None),
            PON_OAM_IGNORED
        );
        frame[21] = 1;
        frame[22..].fill(0);
        assert_eq!(
            receive(&mut live, &identity, &frame[..60], &mut reply, None),
            PON_OAM_IGNORED
        );
        frame[21] = 3;
        assert_eq!(
            receive(&mut live, &identity, &frame[..60], &mut reply, None),
            PON_OAM_IGNORED
        );
        assert!(live.auth == AuthState::Accepted && live.auth_results == session.auth_results);
        assert!(live.extension_selected == session.extension_selected);
    }

    // Same peer Local, but Remote echo withdrawn: no stale auth or selection.
    for mismatch in 0..2 {
        let mut regressed = session.clone();
        let mut information_frame = [0u8; MAX];
        let generation = regressed.generation;
        regressed.extension_selected = true;
        regressed.auth_failure = 7;
        information(&mut regressed, &identity, &mut information_frame);
        information_frame[20..34].copy_from_slice(&regressed.peer_local);
        information_frame[16] = 8;
        information_frame[34..].fill(0);
        if mismatch != 0 {
            information_frame[34] = 2;
            information_frame[35] = 16;
            information_frame[36..50].copy_from_slice(&regressed.last_local);
            information_frame[38] ^= 1;
        }
        assert_eq!(
            receive(&mut regressed, &identity, &information_frame[..60], &mut reply, None),
            PON_OAM_HANDLED
        );
        assert!(!regressed.local_echoed && !regressed.have_sent);
        assert!(regressed.auth == AuthState::Waiting && regressed.auth_failure == 0);
        assert!(!regressed.extension_selected && !regressed.extension_advertised);
        assert!(regressed.extension_version == 0 && regressed.auth_successes == 1);
        assert_eq!(regressed.generation, generation + 1);
        // Continuous EVAL messages do not inherit success or rotate revisions.
        assert_eq!(
            receive(&mut regressed, &identity, &information_frame[..60], &mut reply, None),
            PON_OAM_HANDLED
        );
        assert_eq!(regressed.generation, generation + 1);
    }

    message(&mut frame, challenge);
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        62
    );
    assert_eq!(session.auth, AuthState::Challenge);
    message(&mut frame, rejected);
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        PON_OAM_HANDLED
    );
    assert!(session.auth == AuthState::Rejected && session.auth_failure == 7);
    assert!(session.auth_successes == 1 && session.auth_failures == 1);

    // Version parameters reach the actual C7 identity and firmware Get responses.
    session.extension_version = 0x30;
    message(&mut frame, get);
    let length = receive(&mut session, &identity, &frame[..60], &mut reply, None);
    assert_eq!(length, 87);
    assert!(reply[21] == 2 && reply[25] == 54);
    assert_eq!(&reply[26..34], b"TESTFZA1");
    assert_eq!(&reply[34..40], &identity.mac);
    assert_eq!(&reply[40..48], &identity.hardware[..8]);
    assert_eq!(&reply[48..64], b"\0\0\0\0\0SW-test-456");
    assert_eq!(&reply[64..80], b"\0\0\0\0\0\0\0\0\0\0TYFZA1");
    assert!(reply[83] == 3 && reply[84..87] == identity.firmware);
    // Original CTC2.0/2.1 ONU SN has 38 bytes; CTC3.0 adds equipment ID.
    for version in 0x20u8..=0x21 {
        session.extension_version = version;
        let length = receive(&mut session, &identity, &frame[..60], &mut reply, None);
        assert!(length == 71 && reply[25] == 38);
        assert_eq!(&reply[64..68], &[0xc7, 0, 2, 3]);
        assert_eq!(&reply[68..71], &identity.firmware);
    }
    session.extension_version = 0x30;

    // CTC 00:0d:b6 uses the same typed authentication payload.
    message(&mut frame, challenge);
    frame[18..21].copy_from_slice(&[0x00, 0x0d, 0xb6]);
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        62
    );
    assert_eq!(&reply[18..21], &frame[18..21]);
    frame[23] = 1;
    frame[24] = 1;
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        62
    );
    assert_eq!(&reply[26..40], &[0u8; 14]);
    assert_eq!(&reply[40..50], &identity.loid[..10]);
    frame[23] = 0;
    frame[24] = 1;
    // Unsupported authentication type gets a typed NAK without identity bytes.
    frame[25] = 2;
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        60
    );
    assert!(reply[24] == 2 && reply[25] == 2 && reply[26] == 1);
    for index in 27..60 {
        assert!(reply[index] == 0);
    }
    // Protocol truncation never accepts an auth result or overreads a TLV.
    frame[23] = 0xff;
    frame[24] = 0xff;
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        -errno::EMSGSIZE
    );
    message(&mut frame, accepted);
    assert_eq!(
        receive(&mut session, &identity, &frame[..24], &mut reply, None),
        -errno::EMSGSIZE
    );
    for size in 0..18 {
        assert_eq!(
            receive(&mut session, &identity, &frame[..size], &mut reply, None),
            -errno::EPROTO
        );
    }
    // Link reset preserves diagnostic history and revokes the current success.
    reset(&mut session);
    assert!(session.auth == AuthState::Waiting && session.auth_results == 2);
    assert!(!session.local_echoed && session.generation == 2);
    assert_eq!(
        receive(&mut session, &identity, &frame[..60], &mut reply, None),
        -errno::EAGAIN
    );
    information(&mut session, &identity, &mut frame);
    assert!(frame[22] == 2 && frame[20..34] != local);
}

struct FakeNetwork {
    flags: i32,
    ethtool: Result<EthtoolCmd, i32>,
}

impl Default for FakeNetwork {
    fn default() -> Self {
        FakeNetwork {
            flags: 0x41,
            ethtool: Ok(EthtoolCmd {
                supported: 1 << 5,
                advertising: (1 << 23) | (1 << 29),
                speed: 1000,
                duplex: DUPLEX_FULL,
                autoneg: AUTONEG_ENABLE,
            }),
        }
    }
}

impl Network for FakeNetwork {
    fn port_flags(&mut self, _port: u32) -> Result<i32, i32> {
        Ok(self.flags)
    }

    fn ethtool(&mut self, _port: u32) -> Result<EthtoolCmd, i32> {
        self.ethtool
    }
}

struct CounterEntropy(Arc<AtomicU32>);

impl Entropy for CounterEntropy {
    fn fill_random(&mut self, buffer: &mut [u8]) -> Result<(), i32> {
        let calls = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        for (index, byte) in buffer.iter_mut().enumerate() {
            *byte = (calls as u8).wrapping_add(index as u8);
        }
        Ok(())
    }
}

fn temp_directory(name: &str) -> String {
    let directory = std::env::temp_dir().join(format!(
        "tyfza1-oam-{name}-{}-{}",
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

fn make_backend(directory: &str, entropy: Option<Arc<AtomicU32>>) -> (PonBackend, Arc<AtomicU32>) {
    let mpcp = format!("{directory}/mpcp");
    let counter = entropy.unwrap_or_else(|| Arc::new(AtomicU32::new(0)));
    let backend = PonBackend::create(
        &mpcp,
        Box::new(FakeNetwork::default()),
        Box::new(CounterEntropy(counter.clone())),
        None,
    )
    .unwrap();
    (backend, counter)
}

#[test]
fn openwrt_oam_scope_denies_remote_control_and_keeps_read_only_state() {
    let directory = temp_directory("scope");
    let (mut backend, _) = make_backend(&directory, None);
    backend.epoch = 1;
    let identity = OamIdentity {
        mac: [2, 1, 2, 3, 4, 5],
        ..OamIdentity::default()
    };
    let mut object = [0x37u8, 0, 1, 4, 1, 0, 0, 1];
    let blocked: [(u8, u16, &[u8]); 9] = [
        (0xc9, 1, &[]),
        (9, 5, &[0, 0, 0, 1]),
        (9, 0xb, &[]),
        (9, 0xc, &[0, 0, 0, 2]),
        (0xc7, 0x12, &[1]),
        (0xc7, 0x81, &[1, 1, 0, 0, 0, 2]),
        (0xc7, 0x82, &[1, 1]),
        (0xc7, 0xb1, &[0, 2, 0, 0, 3, 0x84]),
        (0xc7, 0xb2, &[0]),
    ];
    for (branch, leaf, data) in blocked {
        let request = req_with(branch, leaf, &object);
        assert_eq!(backend.set_parameter(&request, data), 0x87);
    }
    std::fs::write(format!("{directory}/epon_tx_control"), "unchanged").unwrap();
    let power: [u8; 12] = [0, 2, 2, 1, 2, 3, 4, 5, 0, 0, 0, 0];
    let request = req_with(0xc7, 0xa1, &object);
    assert_eq!(backend.set_parameter(&request, &power), 0x87);
    assert_eq!(
        std::fs::read_to_string(format!("{directory}/epon_tx_control")).unwrap(),
        "unchanged"
    );
    let _ = std::fs::remove_file(format!("{directory}/epon_tx_control"));
    let mut output = [0u8; MAX];
    for leaf in [0x81u16, 0x82, 0xb1, 0xb2, 0xb3] {
        let request = req_with(0xc7, leaf, &object);
        assert_eq!(
            backend.get_parameter(&request, &mut output),
            -errno::EOPNOTSUPP
        );
    }
    for port in 1u8..=4 {
        object[7] = port;
        let request = req_with(7, 0x25, &object);
        assert_eq!(backend.get_parameter(&request, &mut output), 4);
        assert_eq!(output[3], 2);
    }
    let mut legacy_object = [7u8, 0, 1, 1, 1];
    for port in 1u8..=4 {
        legacy_object[4] = port;
        let request = req_with(7, 0x25, &legacy_object);
        assert_eq!(backend.get_parameter(&request, &mut output), 4);
        assert_eq!(output[3], 2);
    }
    object[7] = 1;
    let request = req_with(7, 0x4f, &object);
    assert_eq!(backend.get_parameter(&request, &mut output), 4);
    assert_eq!(output[3], 2);
    let request = req_with(0xc7, 0x12, &object);
    assert_eq!(backend.get_parameter(&request, &mut output), 1);
    assert_eq!(output[0], 1);
    std::fs::write(format!("{directory}/llid_count"), "1\n").unwrap();
    let request = req_with(0xc7, 0x0c, &object);
    assert_eq!(backend.get_parameter(&request, &mut output), 3);
    assert_eq!(output[1], 0);
    std::fs::write(
        format!("{directory}/transceiver"),
        "temperature_raw=-256 voltage_raw=33000 bias_raw=1234 tx_power_raw=5678 rx_power_raw=65535\n",
    )
    .unwrap();
    let request = req_with(0xc7, 5, &object);
    assert_eq!(backend.get_parameter(&request, &mut output), 10);
    assert!(output[0] == 255 && output[1] == 0);

    // Reject a descriptor-only reboot without swallowing a following valid Set.
    let mut session = OamSession {
        local_echoed: true,
        auth: AuthState::Accepted,
        ..OamSession::default()
    };
    let mut input = [0u8; 60];
    input[12..15].copy_from_slice(&[0x88, 0x09, 0x03]);
    input[17] = 0xfe;
    let payload: [u8; 19] = [
        0x11, 0x11, 0x11, 0x03, 0xc9, 0x00, 0x01, 0xc7, 0x00, 0x08, 0x08, 0x00, 0x00, 0x00, 0x02,
        0x00, 0x00, 0x00, 0xc8,
    ];
    input[18..37].copy_from_slice(&payload);
    let mut reply = [0u8; MAX];
    assert_eq!(
        receive(&mut session, &identity, &input, &mut reply, Some(&mut backend)),
        60
    );
    assert_eq!(
        &reply[22..30],
        &[0xc9, 0x00, 0x01, 0x87, 0xc7, 0x00, 0x08, 0x80]
    );
    assert_eq!(session.auth, AuthState::Accepted);
    input[21..].fill(0);
    input[21] = 0xff;
    input[22] = 2;
    input[24] = 1;
    assert!(receive(&mut session, &identity, &input, &mut reply, Some(&mut backend)) <= 0);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn epon_key_exchange_three_modes_repeat_rotation_and_failures() {
    let directory = temp_directory("key");
    let entropy = Arc::new(AtomicU32::new(0));
    let (mut backend, _) = make_backend(&directory, Some(entropy.clone()));
    backend.llid = 7;
    backend.epoch = 0x0102_0304_0506_0708;
    let identity = OamIdentity::default();
    let mut request = [0u8; 60];
    request[12..15].copy_from_slice(&[0x88, 0x09, 0x03]);
    request[17] = 0xfe;
    request[18..24].copy_from_slice(&[0x11, 0x11, 0x11, 0x09, 0, 0]);
    let mut reply = [0u8; MAX];
    let modes = ["epon", "epon-d10g", "epon-bi10g"];
    for (mode_index, mode) in modes.iter().enumerate() {
        let mut session = OamSession {
            local_echoed: true,
            ..OamSession::default()
        };
        let width = if mode_index == 0 { 3 } else { 9 };
        let calls = entropy.load(Ordering::SeqCst);
        std::fs::write(
            format!("{directory}/serdes"),
            format!("mode={mode} configured=1\n"),
        )
        .unwrap();
        request[23] = 0;
        assert_eq!(
            receive(&mut session, &identity, &request, &mut reply, Some(&mut backend)),
            60
        );
        assert_eq!(entropy.load(Ordering::SeqCst), calls + 1);
        assert!(reply[21] == 9 && reply[22] == 1 && reply[23] == 1);
        let previous = reply[24..24 + width].to_vec();
        let installed = std::fs::read(format!("{directory}/epon_key")).unwrap();
        assert_eq!(installed.len(), width + 10);
        assert!(installed[0] == 7 && installed[1] == 1);
        assert_eq!(&installed[2..10], &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(&installed[10..], &previous[..]);
        assert_eq!(
            receive(&mut session, &identity, &request, &mut reply, Some(&mut backend)),
            60
        );
        assert_eq!(entropy.load(Ordering::SeqCst), calls + 1);
        assert_eq!(&reply[24..24 + width], &previous[..]);
        request[23] = 1;
        assert_eq!(
            receive(&mut session, &identity, &request, &mut reply, Some(&mut backend)),
            60
        );
        assert_eq!(entropy.load(Ordering::SeqCst), calls + 2);
        assert_eq!(reply[23], 0);
        reset(&mut session);
        assert!(session.key_length == 0 && session.key == [0u8; 9]);
        session.local_echoed = true;
        let key_path = format!("{directory}/epon_key");
        std::fs::remove_file(&key_path).unwrap();
        std::fs::create_dir(&key_path).unwrap();
        assert!(receive(&mut session, &identity, &request, &mut reply, Some(&mut backend)) < 0);
        assert!(session.key_length == 0 && !session.extension_selected);
        std::fs::remove_dir(&key_path).unwrap();
        assert_eq!(
            receive(&mut session, &identity, &request, &mut reply, Some(&mut backend)),
            60
        );
        assert_eq!(session.key_length as usize, width);
        request[23] = 2;
        assert_eq!(
            receive(&mut session, &identity, &request, &mut reply, Some(&mut backend)),
            -errno::EPROTO
        );
        let _ = std::fs::remove_file(&key_path);
    }
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn management_holdover_and_sla_wire_formats() {
    let directory = temp_directory("management");
    let (mut backend, _) = make_backend(&directory, None);
    backend.llid = 1;
    backend.epoch = 0x0102_0304_0506_0708;
    let request = |branch: u8, leaf: u16| OamRequest {
        version: 0,
        branch,
        leaf,
        object: None,
        parameters: None,
    };
    let power: [u8; 12] = [0, 2, 2, 1, 2, 3, 4, 5, 0, 0, 0, 0];
    assert_eq!(backend.set_parameter(&request(0xc7, 0xa1), &power), 0x87);
    let mut hold: [u8; 8] = [0, 0, 0, 2, 0, 0, 0, 200];
    assert_eq!(backend.set_parameter(&request(0xc7, 8), &hold), 0x80);
    let raw = std::fs::read(format!("{directory}/epon_holdover")).unwrap();
    assert_eq!(raw.len(), 12);
    assert!(raw[0] == 1 && raw[9] == 1 && raw[10] == 0 && raw[11] == 200);
    std::fs::write(
        format!("{directory}/epon_holdover"),
        [0u8, 0, 0, 0, 0, 1, 0, 0xc8],
    )
    .unwrap();
    let mut output = [0u8; MAX];
    assert_eq!(backend.get_parameter(&request(0xc7, 8), &mut output), 8);
    assert_eq!(&output[..8], &hold);
    hold[5] = 1;
    assert_eq!(backend.set_parameter(&request(0xc7, 8), &hold), 0x86);
    let sla: [u8; 18] = [1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 100, 3, 232, 5];
    assert_eq!(backend.set_parameter(&request(0xc7, 6), &sla), 0x80);
    let raw = std::fs::read(format!("{directory}/epon_sla")).unwrap();
    assert_eq!(raw.len(), 9 + 18);
    assert_eq!(&raw[..9], &[1, 1, 2, 3, 4, 5, 6, 7, 8]);
    let mut record = vec![0u8; 89];
    record[0] = 18;
    record[1..19].copy_from_slice(&sla);
    let mut file = vec![0u8; 89 + 89];
    file[89..178].copy_from_slice(&record);
    std::fs::write(format!("{directory}/epon_sla"), &file).unwrap();
    let mut sla_output = [0u8; MAX];
    assert_eq!(backend.get_parameter(&request(0xc7, 6), &mut sla_output), 18);
    assert_eq!(&sla_output[..18], &sla);
    assert_eq!(backend.set_parameter(&request(0xc9, 1), &[]), 0x87);
    let _ = std::fs::remove_dir_all(&directory);
}

struct FecState {
    stored: bool,
    missing: bool,
    reject: bool,
    stale: bool,
}

struct ModelFec(Arc<std::sync::Mutex<FecState>>);

impl FecDevice for ModelFec {
    fn read_status(&mut self) -> Result<String, i32> {
        let state = self.0.lock().unwrap();
        if state.missing {
            return Err(-errno::ENOENT);
        }
        Ok(format!("supported=1 upstream={}\n", u8::from(state.stored)))
    }

    fn write_mode(&mut self, enable: bool) -> Result<(), i32> {
        let mut state = self.0.lock().unwrap();
        if state.reject {
            return Err(-errno::EIO);
        }
        if !state.stale {
            state.stored = enable;
        }
        Ok(())
    }
}

#[test]
fn fec_get_set_follow_successful_hardware_readback() {
    let directory = temp_directory("fec");
    let identity = OamIdentity::default();
    let mpcp = format!("{directory}/mpcp");
    let state = Arc::new(std::sync::Mutex::new(FecState {
        stored: false,
        missing: false,
        reject: false,
        stale: false,
    }));
    let mut backend = PonBackend::create(
        &mpcp,
        Box::new(FakeNetwork::default()),
        Box::new(CounterEntropy(Arc::new(AtomicU32::new(0)))),
        Some(Box::new(ModelFec(state.clone()))),
    )
    .unwrap();
    let mut session = OamSession {
        local_echoed: true,
        have_peer: true,
        have_sent: true,
        peer_flags: 0x10,
        ..OamSession::default()
    };
    let get: [u8; 11] = [0x11, 0x11, 0x11, 1, 7, 1, 0x39, 7, 1, 0x3a, 0];
    let get_reply: [u8; 20] = [
        0x11, 0x11, 0x11, 2, 7, 1, 0x39, 4, 0, 0, 0, 2, 7, 1, 0x3a, 4, 0, 0, 0, 3,
    ];
    let set: [u8; 13] = [0x11, 0x11, 0x11, 3, 7, 1, 0x3a, 4, 0, 0, 0, 2, 0];
    let set_reply: [u8; 9] = [0x11, 0x11, 0x11, 4, 7, 1, 0x3a, 0x80, 0];
    let set_frame = |value: u8| -> [u8; MAX] {
        let mut frame = [0u8; MAX];
        message(&mut frame, &set);
        frame[29] = value;
        frame
    };
    let mut input = [0u8; MAX];
    let mut output = [0u8; MAX];
    message(&mut input, &get);
    assert_eq!(
        receive(&mut session, &identity, &input[..60], &mut output, Some(&mut backend)),
        60
    );
    assert_eq!(&output[18..18 + get_reply.len()], &get_reply);
    input = set_frame(2);
    assert_eq!(
        receive(&mut session, &identity, &input[..60], &mut output, Some(&mut backend)),
        60
    );
    assert_eq!(&output[18..18 + set_reply.len()], &set_reply);
    assert!(state.lock().unwrap().stored);
    // Missing attribute, refused write and stale readback never ACK success.
    state.lock().unwrap().missing = true;
    input = set_frame(3);
    assert_eq!(
        receive(&mut session, &identity, &input[..60], &mut output, Some(&mut backend)),
        60
    );
    assert_eq!(output[25], 0x87);
    {
        let mut model = state.lock().unwrap();
        model.missing = false;
        model.reject = true;
    }
    assert_eq!(
        receive(&mut session, &identity, &input[..60], &mut output, Some(&mut backend)),
        60
    );
    assert_eq!(output[25], 0x87);
    {
        let mut model = state.lock().unwrap();
        model.reject = false;
        model.stale = true;
    }
    assert_eq!(
        receive(&mut session, &identity, &input[..60], &mut output, Some(&mut backend)),
        60
    );
    assert_eq!(output[25], 0x87);
    state.lock().unwrap().stale = false;
    input = set_frame(1);
    assert_eq!(
        receive(&mut session, &identity, &input[..60], &mut output, Some(&mut backend)),
        60
    );
    assert_eq!(output[25], 0x86);
    let _ = std::fs::remove_dir_all(&directory);
}
