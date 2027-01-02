// SPDX-License-Identifier: GPL-2.0-only
//! OMCI transport daemon (`pon-omcid`) for the native RTL9617C ITU backend.
//!
//! Event loop ported line by line from the former `pon-omcid.c`: AF_PACKET
//! socket on `pon-omci`, OMCI engine dispatch with atomic business-path
//! programming, Class 332 MSK handling, notifications and `/var/run/pon-omci`
//! status publication.

#[cfg(target_os = "linux")]
fn main() {
    std::process::exit(imp::run());
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("pon-omcid requires Linux");
    std::process::exit(1);
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::c_void;

    use tyfza1_omci::Agent;
    use tyfza1_omcid::{
        apply_paths, load_identity, publish_status, put_file, read_session, OmciBusiness,
        FIRMWARE_VERSION, PATH_BYTES, PON_SYSFS,
    };
    use tyfza1_support::{errno, log, packet, starttime, strerror};

    const STATUS_PATH: &str = "/var/run/pon-omci";

    pub fn run() -> i32 {
        log::open("pon-omcid");
        let starttime = starttime();
        if starttime.is_empty() {
            eprintln!("OMCI process identity: {}", strerror(errno::EINVAL));
            return 1;
        }
        let identity = match load_identity(
            tyfza1_config::DEFAULT_CONFIG_DIR,
            tyfza1_config::FACTORY_CONFIG_DIR,
            PON_SYSFS,
            FIRMWARE_VERSION,
        ) {
            Ok(identity) => identity,
            Err(error) => {
                eprintln!("OMCI identity: {}", strerror(-error));
                return 1;
            }
        };
        let mut agent = Agent::new(&identity);
        drop(identity);
        let fd = match packet::open_all_socket() {
            Ok(fd) => fd,
            Err(error) => {
                eprintln!("OMCI socket: {}", strerror(-error));
                return 1;
            }
        };
        let ifindex = match packet::interface_index("pon-omci") {
            Ok(ifindex) => ifindex,
            Err(error) => {
                eprintln!("pon-omci: {}", strerror(-error));
                // SAFETY: `fd` is an open socket.
                unsafe { libc::close(fd) };
                return 1;
            }
        };
        if let Err(error) = packet::bind_all(fd, ifindex) {
            eprintln!("OMCI bind: {}", strerror(-error));
            // SAFETY: `fd` is an open socket.
            unsafe { libc::close(fd) };
            return 1;
        }
        let _ = packet::ignore_outgoing(fd);

        let mut paths = vec![0u8; PATH_BYTES];
        let mut business = OmciBusiness::new();
        let mut session: u64 = 0;
        let mut previous_session: u64 = 0;
        let mut received: u64 = 0;
        let mut transmitted: u64 = 0;
        let mut invalid: u64 = 0;
        let mut input = [0u8; 2048];
        let mut output = [0u8; 2048];

        loop {
            if let Some(value) = read_session(PON_SYSFS) {
                session = value;
            }
            if session != previous_session {
                agent.epoch();
                previous_session = session;
            }
            let length = agent.paths(&mut paths);
            if length < 0 {
                // A rejected graph must not leave its previous business mapping active.
                const EMPTY: [u8; 12] = [4, 0, 0, 0, 0, 0, 0, 0, 12, 0, 0, 0];
                let result = if business.length != 0 {
                    apply_paths(&mut business, &EMPTY, PON_SYSFS)
                } else {
                    0
                };
                if result == 0 {
                    business.length = 0;
                }
                business.error = if result != 0 { result } else { length };
            } else if length >= 12 {
                apply_paths(&mut business, &paths[..length as usize], PON_SYSFS);
            }
            let result = publish_status(
                STATUS_PATH,
                &starttime,
                received,
                transmitted,
                invalid,
                &business,
                session,
                agent.led_auth() as u32,
            );
            if result != 0 {
                log::emit(
                    log::LOG_ERR,
                    &format!("OMCI status publish failed: {}", strerror(-result)),
                );
            }
            let mut pollfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: single valid pollfd on the stack.
            let result = unsafe { libc::poll(&mut pollfd, 1, 1000) };
            if result < 0 {
                if tyfza1_support::last_errno() == errno::EINTR {
                    continue;
                }
                break;
            }
            if result == 0 {
                continue;
            }
            // SAFETY: `input` is a writable buffer of `input.len()` bytes.
            let length = unsafe {
                libc::recv(
                    fd,
                    input.as_mut_ptr() as *mut c_void,
                    input.len(),
                    0,
                )
            };
            if length < 0 {
                let error = tyfza1_support::last_errno();
                if error == errno::EINTR || error == errno::ENETDOWN {
                    continue;
                }
                break;
            }
            let length = length as usize;
            received += 1;
            let mut broadcast = [0u8; 18];
            let security_set =
                length >= 12 && (input[2] & 31) == 8 && input[4] == 1 && input[5] == 0x4c;
            let mask_offset = if input[3] == 0x0b { 10 } else { 8 };
            let security_received = if security_set {
                Some(tyfza1_support::monotonic_seconds_nanos())
            } else {
                None
            };
            let mut backend_result: i32 = 0;
            let broadcast_result = agent.broadcast(&input[..length], &mut broadcast);
            if broadcast_result > 0 {
                backend_result = put_file(&format!("{PON_SYSFS}omci_broadcast"), &broadcast);
            }
            let response_length = agent.dispatch_apply(
                &input[..length],
                &mut output,
                &mut backend_result,
                |paths_slice| apply_paths(&mut business, paths_slice, PON_SYSFS),
            );
            if backend_result < 0 {
                business.error = backend_result;
            }
            if response_length < 0 {
                invalid += 1;
                continue;
            }
            // SAFETY: `output` holds `response_length` produced bytes.
            let sent = unsafe {
                libc::send(
                    fd,
                    output.as_ptr() as *const c_void,
                    response_length as usize,
                    0,
                )
            };
            let send_error = if sent < 0 {
                tyfza1_support::last_errno()
            } else {
                0
            };
            if let Some((received_sec, received_nano)) = security_received {
                let (replied_sec, replied_nano) = tyfza1_support::monotonic_seconds_nanos();
                let response_index = if output[3] == 0x0b { 10 } else { 8 };
                let response_octet = output.get(response_index).copied().unwrap_or(0);
                let sent_text = if send_error != 0 {
                    -(send_error as i64)
                } else {
                    sent as i64
                };
                log::emit(
                    log::LOG_INFO,
                    &format!(
                        "Class332 SET rx={received_sec}.{received_nano:09} tx={replied_sec}.{replied_nano:09} tid={:02x}{:02x} mask={:02x}{:02x} backend={backend_result} response={response_octet} sent={sent_text}",
                        input[0], input[1], input[mask_offset], input[mask_offset + 1]
                    ),
                );
            }
            if sent < 0 {
                if send_error == errno::ENETDOWN {
                    continue;
                }
                break;
            }
            transmitted += 1;
            // The response uses the current IK; a completed Class332 exchange installs the next MSK.
            if let Some(key) = agent.session_key() {
                let mut text = String::with_capacity(32);
                for byte in key {
                    text.push_str(&format!("{byte:02x}"));
                }
                let result = put_file(&format!("{PON_SYSFS}omci_msk"), text.as_bytes());
                let (replied_sec, replied_nano) = tyfza1_support::monotonic_seconds_nanos();
                log::emit(
                    log::LOG_INFO,
                    &format!(
                        "Class332 MSK time={replied_sec}.{replied_nano:09} result={result}"
                    ),
                );
                agent.key_complete(result == 0);
            }
            loop {
                let length = agent.notification(&mut output);
                if length <= 0 {
                    break;
                }
                // SAFETY: `output` holds `length` produced bytes.
                let sent = unsafe {
                    libc::send(
                        fd,
                        output.as_ptr() as *const c_void,
                        length as usize,
                        0,
                    )
                };
                if sent < 0 {
                    break;
                }
                transmitted += 1;
            }
        }
        eprintln!("OMCI transport: {}", strerror(tyfza1_support::last_errno()));
        // SAFETY: `fd` is an open socket.
        unsafe { libc::close(fd) };
        drop(agent);
        tyfza1_support::unlink_quiet(STATUS_PATH);
        log::close();
        1
    }
}
