// SPDX-License-Identifier: GPL-2.0-or-later
//! Shared, minimal OS helpers for the TYFZA1 PON user-space daemons.
//!
//! The daemons run on Linux (aarch64 musl) as PID 1 children of procd. The
//! pieces that do not need the kernel stay portable so the host test suite can
//! exercise the file formats and status writers directly.

#![allow(dead_code)]

use std::fs::OpenOptions;
use std::io::Write as _;

/// Linux errno values used by the PON daemons and their protocol return codes.
///
/// The protocol codecs return negated errno values across module boundaries;
/// they are spelled out here so host tests see the same numbers as the target.
pub mod errno {
    pub const EPERM: i32 = 1;
    pub const ENOENT: i32 = 2;
    pub const EINTR: i32 = 4;
    pub const EIO: i32 = 5;
    pub const E2BIG: i32 = 7;
    pub const EAGAIN: i32 = 11;
    pub const ENOMEM: i32 = 12;
    pub const EACCES: i32 = 13;
    pub const EBUSY: i32 = 16;
    pub const EEXIST: i32 = 17;
    pub const ENODEV: i32 = 19;
    pub const EINVAL: i32 = 22;
    pub const ENOSPC: i32 = 28;
    pub const ENAMETOOLONG: i32 = 36;
    pub const ENODATA: i32 = 61;
    pub const EPROTO: i32 = 71;
    pub const EBADMSG: i32 = 74;
    pub const EMSGSIZE: i32 = 90;
    pub const EOPNOTSUPP: i32 = 95;
    pub const ENETDOWN: i32 = 100;
    pub const ETIMEDOUT: i32 = 110;
    pub const ESTALE: i32 = 116;
}

/// Raw errno of the most recent failed OS call.
pub fn last_errno() -> i32 {
    std::io::Error::last_os_error()
        .raw_os_error()
        .unwrap_or(errno::EIO)
}

/// C `strerror()` text, matching what the former C daemons printed.
pub fn strerror(error: i32) -> String {
    let code = if error < 0 { -error } else { error };
    #[cfg(unix)]
    unsafe {
        let pointer = libc::strerror(code);
        if pointer.is_null() {
            return format!("Unknown error {code}");
        }
        std::ffi::CStr::from_ptr(pointer)
            .to_string_lossy()
            .into_owned()
    }
    #[cfg(not(unix))]
    {
        format!("OS error {code}")
    }
}

/// Remove `path`, ignoring a missing file.
pub fn unlink_quiet(path: &str) {
    let _ = std::fs::remove_file(path);
}

/// Monotonic clock in milliseconds (`CLOCK_MONOTONIC`).
#[cfg(unix)]
pub fn monotonic_ms() -> u64 {
    clock_ms(libc::CLOCK_MONOTONIC)
}

/// Process-monotonic fallback for host test builds on non-Unix targets.
#[cfg(not(unix))]
pub fn monotonic_ms() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Boot-time clock in milliseconds (`CLOCK_BOOTTIME`), including suspend.
#[cfg(target_os = "linux")]
pub fn boottime_ms() -> u64 {
    clock_ms(libc::CLOCK_BOOTTIME)
}

#[cfg(unix)]
fn clock_ms(clock: libc::clockid_t) -> u64 {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `now` is a valid writable timespec.
    unsafe {
        libc::clock_gettime(clock, &mut now);
    }
    (now.tv_sec as u64) * 1000 + (now.tv_nsec as u64) / 1_000_000
}

/// `(tv_sec, tv_nsec)` of `CLOCK_MONOTONIC` for syslog timestamps.
#[cfg(unix)]
pub fn monotonic_seconds_nanos() -> (i64, i64) {
    let mut now = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `now` is a valid writable timespec.
    unsafe {
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now);
    }
    (now.tv_sec as i64, now.tv_nsec as i64)
}

/// Process start time token (field 22 of `/proc/self/stat`), or `""`.
///
/// The LuCI/LED consumers compare this token with the value read from
/// `/proc/<pid>/stat` to reject stale status files. A missing or malformed
/// `/proc/self/stat` yields an empty string, exactly like the C helper that
/// left its buffer zeroed.
pub fn starttime() -> String {
    let Ok(data) = std::fs::read("/proc/self/stat") else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&data);
    let Some(position) = text.rfind(')') else {
        return String::new();
    };
    let rest = &text[position + 1..];
    // The first token after ") " is field 3; field 22 is 19 tokens later.
    // `strtok` semantics: runs of spaces and newlines are single separators.
    for (index, token) in rest
        .split(|c| c == ' ' || c == '\n')
        .filter(|token| !token.is_empty())
        .enumerate()
    {
        if index == 19 {
            let mut value = token.to_string();
            value.truncate(31);
            return value;
        }
    }
    String::new()
}

/// Write `content` to `path` through a temporary `path.<pid>` file and rename.
///
/// Returns the negated errno on failure and removes the temporary file in that
/// case. Mirrors the previous `fopen`/`fprintf`/`fclose`/`rename` sequence.
pub fn write_atomic(path: &str, content: &[u8]) -> Result<(), i32> {
    let temporary = format!("{path}.{}", std::process::id());
    let mut file = match OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&temporary)
    {
        Ok(file) => file,
        Err(error) => {
            return Err(-error.raw_os_error().unwrap_or(errno::EIO));
        }
    };
    let write_failed = file.write_all(content).is_err();
    let close_failed = file.flush().is_err();
    drop(file);
    if write_failed || close_failed {
        unlink_quiet(&temporary);
        return Err(-errno::EIO);
    }
    if let Err(error) = std::fs::rename(&temporary, path) {
        unlink_quiet(&temporary);
        return Err(-error.raw_os_error().unwrap_or(errno::EIO));
    }
    Ok(())
}

/// `syslog(3)` wrapper; a no-op on non-Unix hosts.
pub mod log {
    #[cfg(unix)]
    use std::ffi::CString;
    #[cfg(unix)]
    use std::os::raw::c_char;

    pub const LOG_ERR: i32 = 3;
    pub const LOG_INFO: i32 = 6;

    #[cfg(unix)]
    pub fn open(ident: &str) {
        let ident: &'static CString =
            Box::leak(Box::new(CString::new(ident).unwrap_or_else(|_| CString::new("").unwrap())));
        // SAFETY: `ident` lives for the rest of the process.
        unsafe {
            libc::openlog(
                ident.as_ptr(),
                libc::LOG_PID | libc::LOG_DAEMON,
                libc::LOG_DAEMON,
            );
        }
    }

    #[cfg(unix)]
    pub fn emit(priority: i32, message: &str) {
        let text = CString::new(message.replace('\0', " ")).unwrap_or_else(|_| CString::new("").unwrap());
        // SAFETY: a fixed "%s" format keeps message bytes out of the format string.
        unsafe {
            libc::syslog(priority, b"%s\0".as_ptr() as *const c_char, text.as_ptr());
        }
    }

    #[cfg(unix)]
    pub fn close() {
        unsafe {
            libc::closelog();
        }
    }

    #[cfg(not(unix))]
    pub fn open(_ident: &str) {}

    #[cfg(not(unix))]
    pub fn emit(_priority: i32, _message: &str) {}

    #[cfg(not(unix))]
    pub fn close() {}
}

/// Linux packet sockets and ioctl helpers used by the daemons.
#[cfg(target_os = "linux")]
pub mod packet {
    use super::errno;
    use std::os::raw::{c_int, c_ulong, c_void};

    pub const AF_PACKET: c_int = 17;
    pub const SOCK_CLOEXEC: c_int = 0o2000000;
    pub const SOL_PACKET: c_int = 263;
    pub const PACKET_IGNORE_OUTGOING: c_int = 23;
    pub const ETH_P_ALL: u16 = 0x0003;
    pub const OAM_ETHERTYPE: u16 = 0x8809;
    pub const SIOCGIFINDEX: c_ulong = 0x8933;
    pub const SIOCGIFHWADDR: c_ulong = 0x8927;
    pub const SIOCGIFFLAGS: c_ulong = 0x8913;
    pub const SIOCETHTOOL: c_ulong = 0x8946;
    pub const IFF_UP: c_int = 0x1;
    pub const IFF_RUNNING: c_int = 0x40;

    /// Kernel `struct ifreq` (name + 16-byte union, padded to 40 bytes).
    #[repr(C)]
    pub struct IfReq {
        pub name: [u8; 16],
        pub data: [u8; 24],
    }

    impl IfReq {
        pub fn new(name: &str) -> Self {
            let mut request = IfReq {
                name: [0; 16],
                data: [0; 24],
            };
            let bytes = name.as_bytes();
            let length = bytes.len().min(15);
            request.name[..length].copy_from_slice(&bytes[..length]);
            request
        }

        pub fn set_ifindex(&mut self, index: i32) {
            self.data[..4].copy_from_slice(&index.to_ne_bytes());
        }

        pub fn ifindex(&self) -> i32 {
            i32::from_ne_bytes(self.data[..4].try_into().unwrap())
        }

        pub fn flags(&self) -> i16 {
            i16::from_ne_bytes(self.data[..2].try_into().unwrap())
        }

        /// Hardware address bytes of `ifr_hwaddr.sa_data` (sockaddr at offset 0).
        pub fn hwaddr(&self) -> [u8; 6] {
            let mut mac = [0u8; 6];
            mac.copy_from_slice(&self.data[2..8]);
            mac
        }

        pub fn set_pointer(&mut self, pointer: *mut c_void) {
            self.data[..8].copy_from_slice(&(pointer as usize).to_ne_bytes());
        }
    }

    fn htons(value: u16) -> u16 {
        value.to_be()
    }

    /// Open an `AF_PACKET` socket bound to `ETH_P_ALL` for one interface.
    pub fn open_all_socket() -> Result<c_int, i32> {
        // SAFETY: plain socket creation.
        let fd = unsafe {
            libc::socket(
                AF_PACKET,
                libc::SOCK_RAW | SOCK_CLOEXEC,
                htons(ETH_P_ALL) as c_int,
            )
        };
        if fd < 0 {
            return Err(-super::last_errno());
        }
        Ok(fd)
    }

    pub fn interface_index(name: &str) -> Result<i32, i32> {
        let c_name = std::ffi::CString::new(name).map_err(|_| -errno::EINVAL)?;
        // SAFETY: valid NUL-terminated interface name.
        let index = unsafe { libc::if_nametoindex(c_name.as_ptr()) };
        if index == 0 {
            return Err(-super::last_errno());
        }
        Ok(index as i32)
    }

    pub fn bind_all(fd: c_int, ifindex: i32) -> Result<(), i32> {
        let address = libc::sockaddr_ll {
            sll_family: AF_PACKET as u16,
            sll_protocol: htons(ETH_P_ALL),
            sll_ifindex: ifindex,
            sll_hatype: 0,
            sll_pkttype: 0,
            sll_halen: 0,
            sll_addr: [0; 8],
        };
        // SAFETY: address outlives the call.
        let result = unsafe {
            libc::bind(
                fd,
                &address as *const libc::sockaddr_ll as *const libc::sockaddr,
                std::mem::size_of::<libc::sockaddr_ll>() as libc::socklen_t,
            )
        };
        if result != 0 {
            return Err(-super::last_errno());
        }
        Ok(())
    }

    /// `setsockopt(SOL_PACKET, PACKET_IGNORE_OUTGOING, 1)`; best effort.
    pub fn ignore_outgoing(fd: c_int) -> Result<(), i32> {
        let enabled: c_int = 1;
        // SAFETY: `enabled` outlives the call.
        let result = unsafe {
            libc::setsockopt(
                fd,
                SOL_PACKET,
                PACKET_IGNORE_OUTGOING,
                &enabled as *const c_int as *const c_void,
                std::mem::size_of::<c_int>() as libc::socklen_t,
            )
        };
        if result != 0 {
            return Err(-super::last_errno());
        }
        Ok(())
    }

    /// Open the `0x8809` slow-protocol socket used by `pon-oamd`.
    ///
    /// Mirrors the former `packet_socket()`: interface index via ioctl,
    /// hardware address copied from `SIOCGIFHWADDR`, outgoing frames ignored,
    /// then bound to the interface.
    pub fn open_oam_socket(interface: &str, mac: &mut [u8; 6]) -> Result<c_int, i32> {
        // SAFETY: plain socket creation.
        let fd = unsafe {
            libc::socket(
                AF_PACKET,
                libc::SOCK_RAW | SOCK_CLOEXEC,
                htons(OAM_ETHERTYPE) as c_int,
            )
        };
        if fd < 0 {
            return Err(-super::last_errno());
        }
        let mut request = IfReq::new(interface);
        // SAFETY: `request` is a valid ifreq buffer.
        if unsafe { libc::ioctl(fd, SIOCGIFINDEX as _, &mut request) } != 0 {
            let error = -super::last_errno();
            unsafe { libc::close(fd) };
            return Err(error);
        }
        let ifindex = request.ifindex();
        let mut address_request = IfReq::new(interface);
        // SAFETY: `address_request` is a valid ifreq buffer.
        if unsafe { libc::ioctl(fd, SIOCGIFHWADDR as _, &mut address_request) } != 0 {
            let error = -super::last_errno();
            unsafe { libc::close(fd) };
            return Err(error);
        }
        *mac = address_request.hwaddr();
        let enabled: c_int = 1;
        // SAFETY: `enabled` outlives the call.
        if unsafe {
            libc::setsockopt(
                fd,
                SOL_PACKET,
                PACKET_IGNORE_OUTGOING,
                &enabled as *const c_int as *const c_void,
                std::mem::size_of::<c_int>() as libc::socklen_t,
            )
        } != 0
        {
            let error = -super::last_errno();
            unsafe { libc::close(fd) };
            return Err(error);
        }
        let address = libc::sockaddr_ll {
            sll_family: AF_PACKET as u16,
            sll_protocol: htons(OAM_ETHERTYPE),
            sll_ifindex: ifindex,
            sll_hatype: 0,
            sll_pkttype: 0,
            sll_halen: 0,
            sll_addr: [0; 8],
        };
        // SAFETY: address outlives the call.
        if unsafe {
            libc::bind(
                fd,
                &address as *const libc::sockaddr_ll as *const libc::sockaddr,
                std::mem::size_of::<libc::sockaddr_ll>() as libc::socklen_t,
            )
        } != 0
        {
            let error = -super::last_errno();
            unsafe { libc::close(fd) };
            return Err(error);
        }
        Ok(fd)
    }
}
