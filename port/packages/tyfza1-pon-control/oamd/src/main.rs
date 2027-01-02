// SPDX-License-Identifier: GPL-2.0-or-later
//! Native OpenWrt EPON OAM daemon (`pon-oamd`).
//!
//! Event loop ported from the former `pon-oamd.c`: AF_PACKET transport on the
//! per-LLID `pon-oamN` interface, MPCP registration polling, periodic OAM
//! Information PDUs, CTC LOID authentication and `llid-N.json` status files.

#[cfg(target_os = "linux")]
fn main() {
    std::process::exit(imp::run());
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("pon-oamd requires Linux");
    std::process::exit(1);
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::{c_void, CString};
    use std::io::BufRead;
    use std::os::raw::c_int;
    use std::sync::atomic::{AtomicBool, Ordering};

    use tyfza1_oam::{
        information, information_sent, receive, reset, OamIdentity, OamSession, OamParams,
        PonBackend, PON_OAM_FRAME_MAX,
    };
    use tyfza1_oamd::{
        format_check_config, identity_load, parse_registered, publish_status, FIRMWARE_VERSION,
    };
    use tyfza1_support::{errno, log, monotonic_ms, packet, starttime, strerror};

    static RUNNING: AtomicBool = AtomicBool::new(true);

    extern "C" fn stop(_signal: c_int) {
        RUNNING.store(false, Ordering::SeqCst);
    }

    struct Options {
        interface: String,
        llid_index: u32,
        config_dir: String,
        mpcp_status: String,
        state_dir: String,
        check_config: bool,
    }

    impl Default for Options {
        fn default() -> Self {
            Options {
                interface: tyfza1_oamd::DEFAULT_INTERFACE.to_string(),
                llid_index: 0,
                config_dir: tyfza1_oamd::DEFAULT_CONFIG_DIR.to_string(),
                mpcp_status: tyfza1_oamd::DEFAULT_MPCP_STATUS.to_string(),
                state_dir: tyfza1_oamd::DEFAULT_STATE_DIR.to_string(),
                check_config: false,
            }
        }
    }

    fn parse_llid(text: &str) -> Option<u32> {
        // Mirrors strtoul(base 10) acceptance plus the explicit leading-digit check.
        if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let value = text.parse::<u64>().ok()?;
        if value >= 32 {
            return None;
        }
        Some(value as u32)
    }

    fn parse_options(args: &[String]) -> Result<Options, i32> {
        let mut options = Options::default();
        let mut index = 0;
        while index < args.len() {
            let argument = &args[index];
            index += 1;
            if argument == "--" {
                break;
            }
            if !argument.starts_with('-') || argument == "-" {
                // getopt_long permutes non-options to the end; the daemon ignores them.
                continue;
            }
            let (name, inline): (String, Option<String>) = if let Some(rest) = argument.strip_prefix("--") {
                match rest.split_once('=') {
                    Some((name, value)) => (name.to_string(), Some(value.to_string())),
                    None => (rest.to_string(), None),
                }
            } else {
                let mut chars = argument[1..].chars();
                let short = chars.next().unwrap().to_string();
                let rest: String = chars.collect();
                (short, if rest.is_empty() { None } else { Some(rest) })
            };
            let take_value = |inline: Option<String>, index: &mut usize| -> Result<String, i32> {
                if let Some(value) = inline {
                    return Ok(value);
                }
                if *index >= args.len() {
                    return Err(2);
                }
                let value = args[*index].clone();
                *index += 1;
                Ok(value)
            };
            match name.as_str() {
                "interface" | "i" => options.interface = take_value(inline, &mut index)?,
                "llid-index" | "n" => {
                    let value = take_value(inline, &mut index)?;
                    match parse_llid(&value) {
                        Some(llid) => options.llid_index = llid,
                        None => {
                            eprintln!("Invalid LLID index: expected a decimal number from 0 to 31");
                            return Err(2);
                        }
                    }
                }
                "config-dir" | "c" => options.config_dir = take_value(inline, &mut index)?,
                "mpcp-status" | "m" => options.mpcp_status = take_value(inline, &mut index)?,
                "state-dir" | "s" => options.state_dir = take_value(inline, &mut index)?,
                "check-config" | "t" => options.check_config = true,
                _ => return Err(2),
            }
        }
        Ok(options)
    }

    fn read_mpcp(path: &str, llid: u32) -> Result<tyfza1_oamd::Registered, i32> {
        let file = std::fs::File::open(path)
            .map_err(|error| -error.raw_os_error().unwrap_or(errno::EIO))?;
        let mut reader = std::io::BufReader::new(file);
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => Err(-errno::ENODATA),
            Ok(_) => parse_registered(&line, llid),
            Err(_) => Err(-errno::EIO),
        }
    }

    pub fn run() -> i32 {
        let args: Vec<String> = std::env::args().collect();
        let options = match parse_options(&args[1..]) {
            Ok(options) => options,
            Err(code) => return code,
        };
        let mut backend = match PonBackend::init(&options.mpcp_status) {
            Ok(backend) => backend,
            Err(_) => return 2,
        };
        backend.llid = options.llid_index;
        let config = match tyfza1_config::PonConfig::load(&options.config_dir) {
            Ok(config) => config,
            Err(error) => {
                eprintln!("PON identity configuration failed: {}", strerror(-error));
                return 1;
            }
        };
        let mut identity: OamIdentity = match identity_load(&config, FIRMWARE_VERSION) {
            Ok(identity) => identity,
            Err(error) => {
                eprintln!("PON identity configuration failed: {}", strerror(-error));
                return 1;
            }
        };
        if options.check_config {
            print!("{}", format_check_config(&identity));
            return 0;
        }
        // SAFETY: umask has no preconditions.
        unsafe {
            libc::umask(0o077);
        }
        {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = std::fs::DirBuilder::new();
            builder.mode(0o700);
            match builder.create(&options.state_dir) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    eprintln!(
                        "state directory: {}",
                        strerror(error.raw_os_error().unwrap_or(errno::EIO))
                    );
                    return 1;
                }
            }
        }
        let state_path = format!("{}/llid-{}.json", options.state_dir, options.llid_index);
        let lock_path = format!("{}/llid-{}.lock", options.state_dir, options.llid_index);
        let lock_c = CString::new(lock_path).unwrap_or_else(|_| CString::new("/nonexistent").unwrap());
        // SAFETY: valid NUL-terminated path.
        let lock_fd = unsafe {
            libc::open(
                lock_c.as_ptr(),
                libc::O_CREAT | libc::O_RDWR | libc::O_CLOEXEC,
                0o600,
            )
        };
        if lock_fd < 0 {
            eprintln!("OAM instance lock: {}", strerror(tyfza1_support::last_errno()));
            return 1;
        }
        // SAFETY: `lock_fd` is open.
        if unsafe { libc::flock(lock_fd, libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            eprintln!("OAM instance lock: {}", strerror(tyfza1_support::last_errno()));
            // SAFETY: `lock_fd` is open.
            unsafe { libc::close(lock_fd) };
            return 1;
        }
        let fd = match packet::open_oam_socket(&options.interface, &mut identity.mac) {
            Ok(fd) => fd,
            Err(error) => {
                eprintln!("OAM interface {}: {}", options.interface, strerror(-error));
                // SAFETY: `lock_fd` is open.
                unsafe { libc::close(lock_fd) };
                return 1;
            }
        };
        let starttime = starttime();
        // SAFETY: installing a signal handler with no shared state beyond an atomic.
        unsafe {
            let handler: extern "C" fn(c_int) = stop;
            libc::signal(libc::SIGTERM, handler as usize);
            libc::signal(libc::SIGINT, handler as usize);
        }
        log::open("pon-oamd");
        let mut session = OamSession::default();
        reset(&mut session);

        let mut was_holdover = false;
        let mut online = false;
        let mut line_epoch: u64 = 0;
        let mut session_valid = false;
        let mut send_errors: u32 = 0;
        let mut receive_errors: u32 = 0;
        let mut next_information: u64 = 0;
        let mut next_status: u64 = 0;
        let mut auth_result_ms: u64 = 0;
        let mut last_received: u64 = 0;

        while RUNNING.load(Ordering::SeqCst) {
            let now = monotonic_ms();
            let mut holdover = false;
            let mut epoch: u64 = 0;
            let mut link_error = 0;
            let now_online = match read_mpcp(&options.mpcp_status, options.llid_index) {
                Ok(registered) => {
                    epoch = registered.epoch;
                    holdover = registered.holdover;
                    registered.online
                }
                Err(error) => {
                    link_error = error;
                    false
                }
            };
            if was_holdover && !holdover && now_online && epoch == line_epoch {
                last_received = now;
            }
            was_holdover = holdover;
            if now_online != online || epoch != line_epoch {
                reset(&mut session);
                session_valid = false;
                last_received = 0;
                online = now_online;
                line_epoch = epoch;
                backend.epoch = epoch;
                next_information = now;
                log::emit(
                    log::LOG_INFO,
                    &format!(
                        "LLID{} MPCP registered={} generation={}",
                        options.llid_index,
                        u32::from(online),
                        session.generation
                    ),
                );
            }
            if online && !holdover && session_valid && now.wrapping_sub(last_received) >= 5000 {
                reset(&mut session);
                session_valid = false;
                log::emit(
                    log::LOG_INFO,
                    &format!(
                        "LLID{} OAM peer timeout generation={}",
                        options.llid_index, session.generation
                    ),
                );
            }
            if online && now >= next_information {
                let mut output = [0u8; PON_OAM_FRAME_MAX];
                let size = information(&mut session, &identity, &mut output);
                // SAFETY: `output` holds `size` valid bytes.
                let sent = unsafe {
                    libc::send(fd, output.as_ptr() as *const c_void, size, 0)
                };
                if sent == size as isize {
                    information_sent(&mut session, &output);
                } else {
                    send_errors = send_errors.wrapping_add(1);
                }
                next_information = now + 1000;
            }
            if now >= next_status {
                let result = publish_status(
                    &state_path,
                    &starttime,
                    options.llid_index,
                    link_error,
                    online,
                    &session,
                    send_errors,
                    receive_errors,
                    identity.loid_configured,
                    auth_result_ms,
                    backend.management_error,
                );
                if result != 0 {
                    log::emit(
                        log::LOG_ERR,
                        &format!(
                            "LLID{} status publish failed: {}",
                            options.llid_index,
                            strerror(-result)
                        ),
                    );
                }
                next_status = now + 1000;
            }
            let mut pollfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: single valid pollfd on the stack.
            let ready = unsafe { libc::poll(&mut pollfd, 1, 200) };
            if ready < 0 {
                let error = tyfza1_support::last_errno();
                if error == errno::EINTR {
                    continue;
                }
                log::emit(
                    log::LOG_ERR,
                    &format!("OAM select failed: {}", strerror(error)),
                );
                break;
            }
            if ready > 0 && (pollfd.revents & libc::POLLIN) != 0 {
                let mut input = [0u8; PON_OAM_FRAME_MAX];
                // SAFETY: `input` is a writable buffer of `input.len()` bytes.
                let size = unsafe {
                    libc::recv(
                        fd,
                        input.as_mut_ptr() as *mut c_void,
                        input.len(),
                        libc::MSG_DONTWAIT,
                    )
                };
                if size < 0 {
                    receive_errors = receive_errors.wrapping_add(1);
                    continue;
                }
                let size = size as usize;
                if !online {
                    continue;
                }
                let mut output = [0u8; PON_OAM_FRAME_MAX];
                let results_before = session.auth_results;
                let ret = receive(
                    &mut session,
                    &identity,
                    &input[..size],
                    &mut output,
                    Some(&mut backend as &mut dyn OamParams),
                );
                if ret < 0 {
                    receive_errors = receive_errors.wrapping_add(1);
                    continue;
                }
                if ret == 0 {
                    continue;
                }
                last_received = monotonic_ms();
                session_valid = true;
                if ret > 1 {
                    // SAFETY: `output` holds `ret` valid bytes.
                    let sent = unsafe {
                        libc::send(fd, output.as_ptr() as *const c_void, ret as usize, 0)
                    };
                    if sent == ret as isize {
                        session.tx_frames = session.tx_frames.wrapping_add(1);
                    } else {
                        send_errors = send_errors.wrapping_add(1);
                    }
                } else if size >= 18 && input[17] == 0 {
                    next_information = monotonic_ms();
                }
                if session.auth_results != results_before {
                    auth_result_ms = monotonic_ms();
                    log::emit(
                        log::LOG_INFO,
                        &format!(
                            "LLID{} subscriber_auth result={} failure={} generation={}",
                            options.llid_index,
                            session.auth as u8,
                            session.auth_failure,
                            session.generation
                        ),
                    );
                }
                next_status = 0;
            }
        }
        reset(&mut session);
        tyfza1_support::unlink_quiet(&state_path);
        // SAFETY: `fd` and `lock_fd` are open.
        unsafe {
            libc::close(fd);
            libc::close(lock_fd);
        }
        log::close();
        if RUNNING.load(Ordering::SeqCst) { 1 } else { 0 }
    }
}
