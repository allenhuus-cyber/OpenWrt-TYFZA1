// SPDX-License-Identifier: GPL-2.0-or-later
//! Linux-only probe used by `tools/check_epon_native_parameters.py`.
//!
//! Usage: `oam_native <mpcp-status-path> <branch> <leaf> <port> [value-hex]`
//! Prints the numeric result on the first line; `get_parameter` results with a
//! positive length print the raw output bytes as lowercase hex on the second.

#[cfg(target_os = "linux")]
fn main() {
    use tyfza1_oam::{OamParams, OamRequest, PonBackend};

    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: oam_native <mpcp-status-path> <branch> <leaf> <port> [value-hex]");
        std::process::exit(2);
    }
    let device = &args[1];
    let branch: u8 = args[2].parse().expect("branch");
    let leaf: u16 = args[3].parse().expect("leaf");
    let port: u8 = args[4].parse().expect("port");
    let value: Option<Vec<u8>> = args.get(5).map(|hex| {
        (0..hex.len() / 2)
            .map(|index| u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex"))
            .collect()
    });
    let mut backend = match PonBackend::init(device) {
        Ok(backend) => backend,
        Err(_) => {
            println!("-1");
            return;
        }
    };
    let object = [0x37u8, 0, 1, 4, 1, 0, 0, port];
    let request = OamRequest {
        version: 0x30,
        branch,
        leaf,
        object: Some(&object),
        parameters: None,
    };
    match value {
        None => {
            let mut output = [0u8; 1514];
            let length = backend.get_parameter(&request, &mut output);
            println!("{length}");
            if length > 0 {
                let hex: String = output[..length as usize]
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect();
                println!("{hex}");
            }
        }
        Some(value) => {
            println!("{}", backend.set_parameter(&request, &value));
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("oam_native requires Linux");
    std::process::exit(1);
}
