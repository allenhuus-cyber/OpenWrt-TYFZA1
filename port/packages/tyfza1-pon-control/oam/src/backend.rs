// SPDX-License-Identifier: GPL-2.0-or-later
//! CTC OAM parameters backed by native RTL9617C device state.
//!
//! Direct port of the former `pon-backend.c`. File-backed parameters live
//! under the directory that contains the MPCP status file
//! (`<device>/fec`, `<device>/transceiver`, `<device>/epon_sla`,
//! `<device>/epon_holdover`, `<device>/serdes`, `<device>/epon_key`, ...).
//! Port link state goes through `ethool` ioctls on `lan1..lan4`; both system
//! dependencies are traits so the host test suite can substitute fakes.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};

use tyfza1_support::errno;

use crate::protocol::{OamParams, OamRequest};

/// Ethernet link mode reported by the CTC port state attributes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EthtoolCmd {
    pub supported: u32,
    pub advertising: u32,
    pub speed: u32,
    pub duplex: u8,
    pub autoneg: u8,
}

pub const DUPLEX_FULL: u8 = 1;
pub const AUTONEG_ENABLE: u8 = 1;

/// Link-state operations needed by the CTC port attributes.
pub trait Network {
    /// `ifr_flags` of `lan<port+1>` (`IFF_UP`, `IFF_RUNNING`, ...).
    fn port_flags(&mut self, port: u32) -> Result<i32, i32>;
    /// `ETHTOOL_GSET` settings of `lan<port+1>`.
    fn ethtool(&mut self, port: u32) -> Result<EthtoolCmd, i32>;
}

/// Randomness source for fresh churning keys.
pub trait Entropy {
    fn fill_random(&mut self, buffer: &mut [u8]) -> Result<(), i32>;
}

/// Read/write view of the driver's `fec` sysfs attribute.
///
/// Writing programs the hardware mode; reading reports the live state as
/// `supported=1 upstream=<0|1>`. The two directions are separate so tests can
/// model a refused or stale hardware write that leaves the readback unchanged.
pub trait FecDevice {
    /// Return the attribute's first line, or a negative errno.
    fn read_status(&mut self) -> Result<String, i32>;
    /// Write `1\n` / `0\n`; returns a negative errno when the write is refused.
    fn write_mode(&mut self, enable: bool) -> Result<(), i32>;
}

/// Default [`FecDevice`] backed by `<device>/fec`.
pub struct FileFec {
    pub path: String,
}

impl FileFec {
    pub fn new(path: String) -> FileFec {
        FileFec { path }
    }
}

impl FecDevice for FileFec {
    fn read_status(&mut self) -> Result<String, i32> {
        let data = std::fs::read(&self.path).map_err(|error| os_error(&error))?;
        if data.is_empty() {
            return Err(-errno::EIO);
        }
        let line = data.split(|&byte| byte == b'\n').next().unwrap_or(&[]);
        Ok(String::from_utf8_lossy(line).into_owned())
    }

    fn write_mode(&mut self, enable: bool) -> Result<(), i32> {
        let content = if enable { "1\n" } else { "0\n" };
        match write_file(&self.path, content.as_bytes()) {
            0 => Ok(()),
            error => Err(error),
        }
    }
}

const SUPPORTED_10BASET_HALF: u32 = 1 << 0;
const SUPPORTED_10BASET_FULL: u32 = 1 << 1;
const SUPPORTED_100BASET_HALF: u32 = 1 << 2;
const SUPPORTED_100BASET_FULL: u32 = 1 << 3;
const SUPPORTED_1000BASET_HALF: u32 = 1 << 4;
const SUPPORTED_1000BASET_FULL: u32 = 1 << 5;
const ADVERTISED_10BASET_HALF: u32 = 1 << 16;
const ADVERTISED_10BASET_FULL: u32 = 1 << 17;
const ADVERTISED_100BASET_HALF: u32 = 1 << 18;
const ADVERTISED_100BASET_FULL: u32 = 1 << 19;
const ADVERTISED_1000BASET_HALF: u32 = 1 << 20;
const ADVERTISED_1000BASET_FULL: u32 = 1 << 23;
const ADVERTISED_10000BASET_FULL: u32 = 1 << 28;
const ADVERTISED_PAUSE: u32 = 1 << 29;

const IFF_UP: i32 = 0x1;
const IFF_RUNNING: i32 = 0x40;

/// Real Linux implementation of [`Network`] (ioctl on `lan1..lan4`).
#[cfg(target_os = "linux")]
pub struct LinuxNetwork;

#[cfg(target_os = "linux")]
mod linux_net {
    use super::*;
    use std::os::raw::{c_int, c_void};
    use tyfza1_support::packet::{self, IfReq};

    const ETHTOOL_GSET: u32 = 0x00000001;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EthtoolCmdWire {
        cmd: u32,
        supported: u32,
        advertising: u32,
        speed: u16,
        duplex: u8,
        port: u8,
        phy_address: u8,
        transceiver: u8,
        autoneg: u8,
        mdio_support: u8,
        maxtxpkt: u8,
        maxrxpkt: u8,
        speed_hi: u16,
        eth_tp_mdix: u8,
        eth_tp_mdix_ctrl: u8,
        lp_advertising: u32,
        reserved: [u32; 2],
    }

    const _: () = assert!(std::mem::size_of::<EthtoolCmdWire>() == 40);

    fn open_port_socket() -> Result<c_int, i32> {
        // SAFETY: plain socket creation.
        let fd = unsafe {
            libc::socket(
                libc::AF_INET,
                libc::SOCK_DGRAM | packet::SOCK_CLOEXEC,
                0,
            )
        };
        if fd < 0 {
            return Err(-tyfza1_support::last_errno());
        }
        Ok(fd)
    }

    impl Network for LinuxNetwork {
        fn port_flags(&mut self, port: u32) -> Result<i32, i32> {
            let mut request = IfReq::new(&format!("lan{}", port + 1));
            let fd = open_port_socket()?;
            // SAFETY: `request` is a valid ifreq buffer and `fd` is open.
            let result = unsafe { libc::ioctl(fd, packet::SIOCGIFFLAGS as _, &mut request) };
            let error = if result != 0 {
                Some(-tyfza1_support::last_errno())
            } else {
                None
            };
            unsafe { libc::close(fd) };
            match error {
                Some(error) => Err(error),
                None => Ok(request.flags() as i32),
            }
        }

        fn ethtool(&mut self, port: u32) -> Result<EthtoolCmd, i32> {
            let mut wire = EthtoolCmdWire {
                cmd: ETHTOOL_GSET,
                ..EthtoolCmdWire::default()
            };
            let mut request = IfReq::new(&format!("lan{}", port + 1));
            request.set_pointer(&mut wire as *mut EthtoolCmdWire as *mut c_void);
            let fd = open_port_socket()?;
            // SAFETY: `wire` stays alive while the kernel fills the command.
            let result = unsafe { libc::ioctl(fd, packet::SIOCETHTOOL as _, &mut request) };
            let error = if result != 0 {
                Some(-tyfza1_support::last_errno())
            } else {
                None
            };
            unsafe { libc::close(fd) };
            if let Some(error) = error {
                return Err(error);
            }
            let speed = if wire.speed_hi != 0 {
                ((wire.speed_hi as u32) << 16) | wire.speed as u32
            } else {
                wire.speed as u32
            };
            Ok(EthtoolCmd {
                supported: wire.supported,
                advertising: wire.advertising,
                speed,
                duplex: wire.duplex,
                autoneg: wire.autoneg,
            })
        }
    }
}

/// Kernel `getrandom(2)` entropy source.
#[cfg(target_os = "linux")]
pub struct OsEntropy;

#[cfg(target_os = "linux")]
impl Entropy for OsEntropy {
    fn fill_random(&mut self, buffer: &mut [u8]) -> Result<(), i32> {
        let mut offset = 0usize;
        while offset < buffer.len() {
            // SAFETY: writing `len` bytes into the provided buffer slice.
            let result = unsafe {
                libc::getrandom(
                    buffer[offset..].as_mut_ptr() as *mut libc::c_void,
                    buffer.len() - offset,
                    0,
                )
            };
            if result < 0 {
                let error = tyfza1_support::last_errno();
                if error == errno::EINTR {
                    continue;
                }
                return Err(-error);
            }
            if result == 0 {
                return Err(-errno::EIO);
            }
            offset += result as usize;
        }
        Ok(())
    }
}

/// CTC parameter backend bound to one PON device directory.
pub struct PonBackend {
    pub device: String,
    pub llid: u32,
    pub epoch: u64,
    pub management_error: i32,
    net: Box<dyn Network>,
    entropy: Box<dyn Entropy>,
    fec: Box<dyn FecDevice>,
}

fn os_error(error: &std::io::Error) -> i32 {
    -error.raw_os_error().unwrap_or(errno::EIO)
}

fn get32(value: &[u8]) -> u32 {
    u32::from_be_bytes([value[0], value[1], value[2], value[3]])
}

fn put32(value: &mut [u8], number: u32) {
    value[..4].copy_from_slice(&number.to_be_bytes());
}

fn write_file(path: &str, content: &[u8]) -> i32 {
    let mut file = match OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
    {
        Ok(file) => file,
        Err(error) => return os_error(&error),
    };
    let written = file.write_all(content).is_ok();
    let closed = file.flush().is_ok();
    drop(file);
    if written && closed {
        0
    } else {
        -errno::EIO
    }
}

impl PonBackend {
    /// Bind to the directory of the MPCP status file, using the Linux system.
    #[cfg(target_os = "linux")]
    pub fn init(mpcp_path: &str) -> Result<PonBackend, i32> {
        Self::create(
            mpcp_path,
            Box::new(LinuxNetwork),
            Box::new(OsEntropy),
            None,
        )
    }

    /// Bind to `mpcp_path` with explicit system dependencies.
    pub fn create(
        mpcp_path: &str,
        net: Box<dyn Network>,
        entropy: Box<dyn Entropy>,
        fec: Option<Box<dyn FecDevice>>,
    ) -> Result<PonBackend, i32> {
        let Some(slash) = mpcp_path.as_bytes().iter().rposition(|&byte| byte == b'/') else {
            return Err(-errno::EINVAL);
        };
        if slash >= 512 {
            return Err(-errno::ENAMETOOLONG);
        }
        let device = mpcp_path[..slash].to_string();
        let fec = fec.unwrap_or_else(|| Box::new(FileFec::new(format!("{device}/fec"))));
        Ok(PonBackend {
            device,
            llid: 0,
            epoch: 0,
            management_error: 0,
            net,
            entropy,
            fec,
        })
    }

    fn device_path(&self, name: &str) -> String {
        format!("{}/{}", self.device, name)
    }

    fn parse_dev_u32(&self, name: &str, text: &str) -> Result<u32, i32> {
        // `fscanf("%u")`: skip leading whitespace, require decimal digits.
        let trimmed = text.trim_start_matches([' ', '\t', '\r', '\n']);
        let digits: String = trimmed.chars().take_while(|character| character.is_ascii_digit()).collect();
        if digits.is_empty() {
            return Err(-errno::EIO);
        }
        let _ = name;
        digits.parse::<u32>().map_err(|_| -errno::EIO)
    }

    fn port_number(request: &OamRequest<'_>) -> i32 {
        let Some(object) = request.object else {
            return -errno::EINVAL;
        };
        if object.len() < 4 || object[1] != 0 || object[2] != 1 {
            return -errno::EINVAL;
        }
        let port: u32 = if object.len() == 5 {
            object[4] as u32
        } else if object.len() == 8 && object[4] == 1 && object[5] == 0 {
            ((object[6] as u32) << 8) | object[7] as u32
        } else {
            return -errno::EINVAL;
        };
        // CTC UNI and native lan1..4 now both follow the enclosure labels.
        if (1..=4).contains(&port) {
            (port - 1) as i32
        } else {
            -errno::EINVAL
        }
    }

    fn technology(abilities: u32, advertised: bool, value: &mut [u8]) -> i32 {
        // Wire enumerations from eponoamd:0x41d3f8/0x41d62c.
        const MODES: [(u32, u32); 7] = [
            (ADVERTISED_10BASET_HALF, 0xe),
            (ADVERTISED_10BASET_FULL, 0x8e),
            (ADVERTISED_100BASET_HALF, 0x19),
            (ADVERTISED_100BASET_FULL, 0xfc),
            (ADVERTISED_1000BASET_FULL, 0x138),
            (ADVERTISED_10000BASET_FULL, 0x139),
            (ADVERTISED_1000BASET_HALF, 0x192),
        ];
        let mut count = 0usize;
        if !advertised {
            if abilities & (SUPPORTED_10BASET_HALF | SUPPORTED_10BASET_FULL) != 0 {
                count += 1;
                put32(&mut value[4 * count..], 0xe);
            }
            if abilities & (SUPPORTED_100BASET_HALF | SUPPORTED_100BASET_FULL) != 0 {
                count += 1;
                put32(&mut value[4 * count..], 0x19);
            }
            if abilities & (SUPPORTED_1000BASET_HALF | SUPPORTED_1000BASET_FULL) != 0 {
                count += 1;
                put32(&mut value[4 * count..], 0x28);
            }
        } else {
            for (mask, code) in MODES {
                if abilities & mask != 0 {
                    count += 1;
                    put32(&mut value[4 * count..], code);
                }
            }
        }
        put32(value, count as u32);
        (4 * (count + 1)) as i32
    }

    fn port_get(&mut self, request: &OamRequest<'_>, value: &mut [u8]) -> i32 {
        let port = Self::port_number(request);
        if port < 0 {
            return port;
        }
        let port = port as u32;
        let branch = request.branch;
        let leaf = request.leaf;
        if (branch == 7 && leaf == 0x25) || (branch == 0xc7 && leaf == 0x11) {
            let flags = match self.net.port_flags(port) {
                Ok(flags) => flags,
                Err(error) => return error,
            };
            if branch == 7 {
                put32(value, if flags & IFF_UP != 0 { 2 } else { 1 });
                return 4;
            }
            value[0] = u8::from(flags & IFF_RUNNING != 0);
            return 1;
        }
        let settings = match self.net.ethtool(port) {
            Ok(settings) => settings,
            Err(error) => return error,
        };
        if branch == 7 && leaf == 0x4f {
            put32(value, if settings.autoneg == AUTONEG_ENABLE { 2 } else { 1 });
            return 4;
        }
        if branch == 7 && leaf == 0x52 {
            return Self::technology(settings.supported, false, value);
        }
        if branch == 7 && leaf == 0x53 {
            return Self::technology(settings.advertising, true, value);
        }
        if branch == 0xc7 && leaf == 0x1e {
            let speed = settings.speed;
            value[0] = if speed == 1000 {
                5
            } else if speed == 100 {
                if settings.duplex == DUPLEX_FULL { 4 } else { 3 }
            } else if speed == 10 {
                if settings.duplex == DUPLEX_FULL { 2 } else { 1 }
            } else {
                0
            };
            return 1;
        }
        if branch == 0xc7 && leaf == 0x12 {
            value[0] = u8::from(settings.advertising & ADVERTISED_PAUSE != 0);
            return 1;
        }
        -errno::EOPNOTSUPP
    }

    fn fec_read(&mut self) -> i32 {
        let line = match self.fec.read_status() {
            Ok(line) => line,
            Err(error) => return error,
        };
        if !line.contains("supported=1") {
            return -errno::EPROTO;
        }
        let Some(position) = line.find("upstream=") else {
            return -errno::EPROTO;
        };
        let rest = line[position + "upstream=".len()..].trim_start_matches([' ', '\t']);
        let digits: String = rest.chars().take_while(|character| character.is_ascii_digit()).collect();
        if digits.is_empty() {
            return -errno::EPROTO;
        }
        match digits.parse::<u32>() {
            Ok(value) if value <= 1 => value as i32,
            _ => -errno::EPROTO,
        }
    }

    fn transceiver_get(&self, value: &mut [u8]) -> i32 {
        let text = match std::fs::read_to_string(self.device_path("transceiver")) {
            Ok(text) => text,
            Err(error) => return os_error(&error),
        };
        let bytes = text.as_bytes();
        let mut cursor = 0usize;
        let mut numbers = [0i64; 5];
        const KEYS: [&str; 5] = [
            "temperature_raw=",
            "voltage_raw=",
            "bias_raw=",
            "tx_power_raw=",
            "rx_power_raw=",
        ];
        for (index, key) in KEYS.iter().enumerate() {
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if !text[cursor..].starts_with(*key) {
                return -errno::EIO;
            }
            cursor += key.len();
            let start = cursor;
            if cursor < bytes.len() && (bytes[cursor] == b'-' || bytes[cursor] == b'+') {
                cursor += 1;
            }
            let digits_start = cursor;
            while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
                cursor += 1;
            }
            if cursor == digits_start {
                return -errno::EIO;
            }
            match text[start..cursor].parse::<i64>() {
                Ok(number) => numbers[index] = number,
                Err(_) => return -errno::EIO,
            }
        }
        let raw: [u16; 5] = [
            numbers[0] as u16,
            numbers[1] as u64 as u16,
            numbers[2] as u64 as u16,
            numbers[3] as u64 as u16,
            numbers[4] as u64 as u16,
        ];
        for (index, word) in raw.iter().enumerate() {
            value[index * 2..index * 2 + 2].copy_from_slice(&word.to_be_bytes());
        }
        10
    }

    fn capabilities_get(&mut self, leaf: u16, value: &mut [u8]) -> i32 {
        if leaf == 0xc {
            let text = match std::fs::read_to_string(self.device_path("llid_count")) {
                Ok(text) => text,
                Err(error) => return os_error(&error),
            };
            let llids = match self.parse_dev_u32("llid_count", &text) {
                Ok(value) => value,
                Err(error) => return error,
            };
            value[0] = 1; // IPv6 aware.
            value[1] = 0; // Transmitter control is local-only, not an OAM capability.
            value[2] = llids as u8;
            return 3;
        }
        let mut gigabit = 0u8;
        let mut fast = 0u8;
        let mut gigabit_mask: u64 = 0;
        let mut fast_mask: u64 = 0;
        for port in 0..4u32 {
            let settings = match self.net.ethtool(port) {
                Ok(settings) => settings,
                Err(error) => return error,
            };
            if settings.supported & (SUPPORTED_1000BASET_FULL | SUPPORTED_1000BASET_HALF) != 0 {
                gigabit = gigabit.wrapping_add(1);
                gigabit_mask |= 1 << port;
            } else if settings.supported & (SUPPORTED_100BASET_FULL | SUPPORTED_100BASET_HALF) != 0 {
                fast = fast.wrapping_add(1);
                fast_mask |= 1 << port;
            }
        }
        if leaf == 4 {
            value[..26].fill(0);
            value[0] = u8::from(gigabit > 0) | (u8::from(fast > 0) << 1);
            value[1] = gigabit;
            value[10] = fast;
            for port in 0..8u32 {
                value[9 - port as usize] = (gigabit_mask >> (port * 8)) as u8;
                value[18 - port as usize] = (fast_mask >> (port * 8)) as u8;
            }
            // Native EPON PUC/PDC provide eight CoS queues per port.
            value[21] = 8;
            value[22] = 8;
            value[23] = 8;
            value[24] = 8;
            return 26;
        }
        // The factory HGU layout has five interface-type records. Report only
        // interfaces with a native consumer; no fictitious voice service.
        value[..40].fill(0);
        value[4] = 1;
        value[6] = 1;
        value[8] = 5;
        value[14] = gigabit;
        value[18] = 1;
        value[20] = fast;
        value[24] = 2;
        value[30] = 7;
        value[36] = 6;
        40
    }

    fn read_records(&self, name: &str, record: usize, index: u32) -> Result<Vec<u8>, i32> {
        let mut file = match std::fs::File::open(self.device_path(name)) {
            Ok(file) => file,
            Err(error) => return Err(os_error(&error)),
        };
        let offset = index as u64 * record as u64;
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return Err(-errno::EIO);
        }
        let mut raw = vec![0u8; record];
        if file.read_exact(&mut raw).is_err() {
            return Err(-errno::EIO);
        }
        Ok(raw)
    }

    fn sla_get(&self, value: &mut [u8]) -> i32 {
        let raw = match self.read_records("epon_sla", 89, self.llid) {
            Ok(raw) => raw,
            Err(error) => return error,
        };
        if raw[0] == 0 || raw[0] > 88 {
            return -errno::EPROTO;
        }
        let length = raw[0] as usize;
        value[..length].copy_from_slice(&raw[1..1 + length]);
        length as i32
    }

    fn epoch_bytes(&self) -> [u8; 8] {
        self.epoch.to_be_bytes()
    }

    fn sla_set(&self, value: &[u8]) -> i32 {
        let size = value.len();
        if size == 0 || size > 88 {
            return -errno::EINVAL;
        }
        let mut raw = vec![0u8; size + 9];
        raw[0] = self.llid as u8;
        raw[1..9].copy_from_slice(&self.epoch_bytes());
        raw[9..].copy_from_slice(value);
        write_file(&self.device_path("epon_sla"), &raw)
    }

    fn holdover_get(&self, value: &mut [u8]) -> i32 {
        let raw = match self.read_records("epon_holdover", 4, self.llid) {
            Ok(raw) => raw,
            Err(error) => return error,
        };
        let first = ((raw[0] as u32) << 8 | raw[1] as u32) + 1;
        let second = (raw[2] as u32) << 8 | raw[3] as u32;
        put32(value, first);
        put32(&mut value[4..], second);
        8
    }

    fn holdover_set(&self, value: &[u8]) -> i32 {
        if value.len() != 8 {
            return -errno::EINVAL;
        }
        let state = get32(value);
        let duration = get32(&value[4..]);
        if (state != 1 && state != 2) || duration > 65535 {
            return -errno::EINVAL;
        }
        let mut raw = [0u8; 12];
        raw[0] = self.llid as u8;
        raw[1..9].copy_from_slice(&self.epoch_bytes());
        raw[9] = (state - 1) as u8;
        raw[10] = (duration >> 8) as u8;
        raw[11] = duration as u8;
        write_file(&self.device_path("epon_holdover"), &raw)
    }
}

impl OamParams for PonBackend {
    fn get_parameter(&mut self, request: &OamRequest<'_>, value: &mut [u8]) -> i32 {
        let branch = request.branch;
        let leaf = request.leaf;
        if branch == 0xc7 && leaf == 6 {
            return self.sla_get(value);
        }
        if branch == 0xc7 && leaf == 8 {
            return self.holdover_get(value);
        }
        if branch == 0xc7 && leaf == 5 {
            return self.transceiver_get(value);
        }
        if branch == 0xc7 && (leaf == 4 || leaf == 7 || leaf == 0xc) {
            return self.capabilities_get(leaf, value);
        }
        if (branch == 7 && (leaf == 0x25 || leaf == 0x4f || leaf == 0x52 || leaf == 0x53))
            || (branch == 0xc7 && (leaf == 0x11 || leaf == 0x12 || leaf == 0x1e))
        {
            return self.port_get(request, value);
        }
        if branch != 7 || (leaf != 0x139 && leaf != 0x13a) {
            return -errno::EOPNOTSUPP;
        }
        if value.len() < 4 {
            return -errno::EMSGSIZE;
        }
        let fec = self.fec_read();
        if fec < 0 {
            return fec;
        }
        value[..4].fill(0);
        value[3] = if leaf == 0x139 {
            2
        } else if fec != 0 {
            2
        } else {
            3
        };
        4
    }

    fn set_parameter(&mut self, request: &OamRequest<'_>, value: &[u8]) -> u8 {
        let branch = request.branch;
        let leaf = request.leaf;
        let indication = |result: i32| -> u8 {
            if result == 0 {
                0x80
            } else if result == -errno::EINVAL {
                0x86
            } else {
                0x87
            }
        };
        if branch == 0xc7 && leaf == 8 {
            let result = self.holdover_set(value);
            self.management_error = result;
            return indication(result);
        }
        if branch == 0xc7 && leaf == 6 {
            let result = self.sla_set(value);
            self.management_error = result;
            return indication(result);
        }
        if branch != 7 || leaf != 0x13a {
            return 0x87;
        }
        if value.len() != 4 || value[0] != 0 || value[1] != 0 || value[2] != 0
            || (value[3] != 2 && value[3] != 3)
        {
            return 0x86;
        }
        if self.fec_read() < 0 {
            return 0x87;
        }
        if self.fec.write_mode(value[3] == 2).is_err() {
            return 0x87;
        }
        // The response is successful only after the live kernel reads back the mode.
        if self.fec_read() == i32::from(value[3] == 2) {
            0x80
        } else {
            0x87
        }
    }

    fn churning_key(&mut self, index: u8, key: &mut [u8; 9], length: u8) -> i32 {
        let text = match std::fs::read_to_string(self.device_path("serdes")) {
            Ok(text) => text,
            Err(error) => return os_error(&error),
        };
        let Some(rest) = text.strip_prefix("mode=") else {
            return -errno::EIO;
        };
        let rest = rest.trim_start_matches([' ', '\t', '\r', '\n']);
        let mode: String = rest
            .chars()
            .take(31)
            .take_while(|character| !character.is_whitespace())
            .collect();
        if mode.is_empty() {
            return -errno::EIO;
        }
        let width: usize = match mode.as_str() {
            "epon" => 3,
            "epon-d10g" | "epon-bi10g" => 9,
            _ => return -errno::EOPNOTSUPP,
        };
        if length != 0 && length as usize != width {
            return -errno::ESTALE;
        }
        if length == 0 {
            if let Err(error) = self.entropy.fill_random(&mut key[..width]) {
                return error;
            }
        }
        let mut data = [0u8; 19];
        data[0] = self.llid as u8;
        data[1] = index;
        data[2..10].copy_from_slice(&self.epoch_bytes());
        data[10..10 + width].copy_from_slice(&key[..width]);
        if write_file(&self.device_path("epon_key"), &data[..10 + width]) != 0 {
            return -errno::EIO;
        }
        width as i32
    }
}
