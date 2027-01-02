// SPDX-License-Identifier: GPL-2.0-or-later
//! `pon-identity <sysfs-identity-file>`: write the configured ITU identity.

#[cfg(unix)]
fn main() {
    std::process::exit(imp::run());
}

#[cfg(not(unix))]
fn main() {
    eprintln!("pon-identity requires Unix");
    std::process::exit(1);
}

#[cfg(unix)]
mod imp {
    use std::ffi::{c_void, CString};

    use tyfza1_config::PonConfig;
    use tyfza1_identity::{prepare_identity, PrepareError};
    use tyfza1_support::{errno, strerror};

    pub fn run() -> i32 {
        let args: Vec<String> = std::env::args().collect();
        if args.len() != 2 {
            eprintln!("Usage: pon-identity /sys/.../gpon_identity or xgpon_identity");
            return 2;
        }
        let config = match PonConfig::load(tyfza1_config::DEFAULT_CONFIG_DIR) {
            Ok(config) => config,
            Err(error) => {
                eprintln!("PON configuration load: {}", strerror(-error));
                return 1;
            }
        };
        let payload = match prepare_identity(&config) {
            Ok(payload) => payload,
            Err(PrepareError::Serial) => {
                eprintln!("PON serial_number must be VVVVXXXXXXXX or 16 hex digits");
                return 1;
            }
            Err(PrepareError::PasswordTooLong(size)) => {
                eprintln!("PON authentication value exceeds {size} bytes");
                return 1;
            }
        };
        let target = CString::new(args[1].as_str()).unwrap_or_else(|_| CString::new("").unwrap());
        // SAFETY: valid NUL-terminated path.
        let fd = unsafe { libc::open(target.as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC) };
        if fd < 0 {
            eprintln!(
                "PON identity interface: {}",
                strerror(tyfza1_support::last_errno())
            );
            return 1;
        }
        // SAFETY: `payload` is a readable buffer of `payload.len()` bytes.
        let written = unsafe {
            libc::write(
                fd,
                payload.as_ptr() as *const c_void,
                payload.len(),
            )
        };
        // SAFETY: `fd` is open.
        unsafe { libc::close(fd) };
        if written != payload.len() as isize {
            let error = if written < 0 {
                tyfza1_support::last_errno()
            } else {
                errno::EIO
            };
            eprintln!("PON identity write: {}", strerror(error));
            1
        } else {
            0
        }
    }
}
