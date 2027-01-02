// SPDX-License-Identifier: GPL-2.0-or-later
//! Native IEEE802.3ah EPON OAM discovery and CTC LOID identity codec.
//!
//! Protocol layouts are cross-checked with CTC interoperability traces and the
//! TYFZA1 OAM DAL; this is a direct port of the former `pon-oam.c`. Input and
//! output are ordinary Ethernet frames and each Linux interface owns one LLID.
//!
//! Receive results keep the C convention so callers and tests share one
//! contract: negative errno = invalid, `0` = ignored, `1` = handled without a
//! reply, `60..=1514` = validated reply length. Only handled PDUs are live.

use tyfza1_support::errno;

pub const PON_OAM_FRAME_MAX: usize = 1514;
pub const PON_OAM_IGNORED: i32 = 0;
pub const PON_OAM_HANDLED: i32 = 1;

const LOCAL_EVAL: u16 = 0x0008;
const LOCAL_STABLE: u16 = 0x0010;
const REMOTE_EVAL: u16 = 0x0020;
const REMOTE_STABLE: u16 = 0x0040;

/// One decoded OAM variable/object request passed to the CTC backend.
#[derive(Clone, Copy, Debug)]
pub struct OamRequest<'a> {
    pub version: u8,
    pub branch: u8,
    pub leaf: u16,
    /// Last `0x36`/`0x37` object descriptor seen in this PDU (CTC keeps the
    /// object context for the variable descriptors that follow it).
    pub object: Option<&'a [u8]>,
    /// Optional parameter bytes (AlarmThreshold Get alarm ID).
    pub parameters: Option<&'a [u8]>,
}

/// Native-device backend used by CTC variable Get/Set and churning-key PDUs.
pub trait OamParams {
    /// Return the number of bytes written to `value`, or a negative errno.
    fn get_parameter(&mut self, request: &OamRequest<'_>, value: &mut [u8]) -> i32;
    /// Return the CTC indication octet (`0x80` success, `0x86`/`0x87` error).
    fn set_parameter(&mut self, request: &OamRequest<'_>, value: &[u8]) -> u8;
    /// Produce or repeat the 3/9-byte churning key; returns the length or a
    /// negative errno.
    fn churning_key(&mut self, index: u8, key: &mut [u8; 9], length: u8) -> i32;
}

/// Static ONU identity advertised through OAM discovery, authentication and
/// CTC variable responses.
#[derive(Clone, Debug)]
pub struct OamIdentity {
    pub mac: [u8; 6],
    pub loid: [u8; 24],
    pub password: [u8; 12],
    pub vendor: [u8; 4],
    pub model: [u8; 4],
    pub equipment: [u8; 20],
    pub hardware: [u8; 16],
    pub software: [u8; 16],
    pub firmware: [u8; 3],
    pub loid_configured: bool,
}

impl Default for OamIdentity {
    fn default() -> Self {
        OamIdentity {
            mac: [0; 6],
            loid: [0; 24],
            password: [0; 12],
            vendor: [0; 4],
            model: [0; 4],
            equipment: [0; 20],
            hardware: [0; 16],
            software: [0; 16],
            firmware: [0; 3],
            loid_configured: false,
        }
    }
}

/// Subscriber authentication state published in `llid-N.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthState {
    Waiting = 0,
    Challenge = 1,
    Accepted = 2,
    Rejected = 3,
}

impl AuthState {
    pub fn as_str(self) -> &'static str {
        match self {
            AuthState::Waiting => "waiting",
            AuthState::Challenge => "challenge",
            AuthState::Accepted => "accepted",
            AuthState::Rejected => "rejected",
        }
    }
}

/// Per-LLID OAM session state.
#[derive(Clone, Debug)]
pub struct OamSession {
    pub peer_local: [u8; 14],
    pub last_local: [u8; 14],
    pub extension_oui: [u8; 3],
    pub extension_version: u8,
    pub peer_flags: u16,
    pub have_peer: bool,
    pub have_sent: bool,
    pub local_echoed: bool,
    pub extension_selected: bool,
    pub extension_advertised: bool,
    pub key: [u8; 9],
    pub key_length: u8,
    pub key_index: u8,
    pub auth: AuthState,
    pub auth_failure: u8,
    pub generation: u32,
    pub rx_frames: u32,
    pub tx_frames: u32,
    pub auth_challenges: u32,
    pub auth_results: u32,
    pub auth_successes: u32,
    pub auth_failures: u32,
}

impl Default for OamSession {
    fn default() -> Self {
        OamSession {
            peer_local: [0; 14],
            last_local: [0; 14],
            extension_oui: [0; 3],
            extension_version: 0,
            peer_flags: 0,
            have_peer: false,
            have_sent: false,
            local_echoed: false,
            extension_selected: false,
            extension_advertised: false,
            key: [0; 9],
            key_length: 0,
            key_index: 0,
            auth: AuthState::Waiting,
            auth_failure: 0,
            generation: 0,
            rx_frames: 0,
            tx_frames: 0,
            auth_challenges: 0,
            auth_results: 0,
            auth_successes: 0,
            auth_failures: 0,
        }
    }
}

fn be16(data: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([data[offset], data[offset + 1]])
}

fn put_be16(data: &mut [u8], offset: usize, value: u16) {
    data[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}

fn ctc_oui(oui: &[u8]) -> bool {
    oui.len() >= 3 && (&oui[..3] == [0x11, 0x11, 0x11] || &oui[..3] == [0x00, 0x0d, 0xb6])
}

/// Reset per-session discovery/authentication state, rotating the generation.
pub fn reset(session: &mut OamSession) {
    session.have_peer = false;
    session.have_sent = false;
    session.local_echoed = false;
    session.extension_selected = false;
    session.extension_advertised = false;
    session.extension_version = 0;
    session.key = [0; 9];
    session.key_length = 0;
    session.extension_oui = [0; 3];
    session.peer_flags = 0;
    session.auth = AuthState::Waiting;
    session.auth_failure = 0;
    session.generation = session.generation.wrapping_add(1);
}

/// Local/remote discovery state flags carried in the OAM PDU header.
pub fn flags(session: &OamSession) -> u16 {
    let mut flags = if session.have_peer {
        if session.local_echoed {
            LOCAL_STABLE
        } else {
            LOCAL_EVAL
        }
    } else {
        0
    };
    if session.peer_flags & LOCAL_STABLE != 0 {
        flags |= REMOTE_STABLE;
    } else if session.peer_flags & LOCAL_EVAL != 0 {
        flags |= REMOTE_EVAL;
    }
    flags
}

fn local_information(session: &OamSession, local: &mut [u8]) {
    // OAM version1, revision0, active, unidirectional/variable-request capability.
    const INFORMATION: [u8; 14] = [1, 0, 0, 6, 0x14, 5, 0xee, 0, 0x0d, 0xb6, 0x4d, 0x15, 1, 0];
    local[..14].copy_from_slice(&INFORMATION);
    put_be16(local, 1, session.generation as u16);
}

fn ethernet_header(
    session: &OamSession,
    identity: &OamIdentity,
    output: &mut [u8; PON_OAM_FRAME_MAX],
    code: u8,
) {
    const DESTINATION: [u8; 6] = [1, 0x80, 0xc2, 0, 0, 2];
    output.fill(0);
    output[..6].copy_from_slice(&DESTINATION);
    output[6..12].copy_from_slice(&identity.mac);
    output[12] = 0x88;
    output[13] = 9;
    output[14] = 3;
    put_be16(output, 15, flags(session));
    output[17] = code;
}

/// Build the periodic Information OAM PDU from the current session.
pub fn information(
    session: &mut OamSession,
    identity: &OamIdentity,
    output: &mut [u8; PON_OAM_FRAME_MAX],
) -> usize {
    let mut offset = 18;
    ethernet_header(session, identity, output, 0);
    output[offset] = 1;
    output[offset + 1] = 16;
    offset += 2;
    let mut local = [0u8; 14];
    local_information(session, &mut local);
    output[offset..offset + 14].copy_from_slice(&local);
    offset += 14;
    if session.have_peer {
        output[offset] = 2;
        output[offset + 1] = 16;
        offset += 2;
        output[offset..offset + 14].copy_from_slice(&session.peer_local);
        offset += 14;
    }
    if session.extension_advertised || session.extension_selected {
        output[offset] = 0xfe;
        offset += 1;
        output[offset] = if session.extension_selected { 7 } else { 11 };
        offset += 1;
        output[offset..offset + 3].copy_from_slice(&session.extension_oui);
        offset += 3;
        output[offset] = 1;
        offset += 1;
        output[offset] = if session.extension_selected {
            session.extension_version
        } else {
            0
        };
        offset += 1;
        if !session.extension_selected {
            output[offset..offset + 3].copy_from_slice(&session.extension_oui);
            offset += 3;
            output[offset] = session.extension_version;
            offset += 1;
        }
    }
    offset += 2; // end TLV and zero Ethernet padding
    offset.max(60)
}

/// Record that an Information PDU built by [`information`] was transmitted.
pub fn information_sent(session: &mut OamSession, frame: &[u8]) {
    session.last_local.copy_from_slice(&frame[20..34]);
    session.have_sent = true;
    session.tx_frames = session.tx_frames.wrapping_add(1);
}

fn receive_information(session: &mut OamSession, input: &[u8]) -> i32 {
    let length = input.len();
    let mut local: Option<(usize, usize)> = None;
    let mut remote: Option<(usize, usize)> = None;
    let mut extension: Option<(usize, usize)> = None;
    let mut offset = 18;
    while offset < length {
        let kind = input[offset];
        if kind == 0 {
            break;
        }
        if offset + 2 > length {
            return -errno::EMSGSIZE;
        }
        let size = input[offset + 1] as usize;
        if size < 2 || offset + size > length {
            return -errno::EMSGSIZE;
        }
        if kind == 1 || kind == 2 {
            if size != 16 || (kind == 1 && local.is_some()) || (kind == 2 && remote.is_some()) {
                return -errno::EPROTO;
            }
            let value = (offset + 2, 14);
            if kind == 1 {
                local = Some(value);
            } else {
                remote = Some(value);
            }
        } else if kind == 0xfe && size >= 7 && ctc_oui(&input[offset + 2..]) {
            if (size - 7) % 4 != 0 {
                return -errno::EPROTO;
            }
            extension = Some((offset, size));
        }
        offset += size;
    }
    let Some((local_start, _)) = local else {
        return -errno::EPROTO;
    };
    let local = &input[local_start..local_start + 14];
    let remote = remote.map(|(start, _)| &input[start..start + 14]);
    // A missing/mismatched Remote echo ends the established discovery session,
    // even when the peer's Local TLV has not changed. Require a new revision
    // echo before accepting authentication for the next session.
    let echoed = remote.is_some() && session.have_sent && remote == Some(&session.last_local[..]);
    // An OLT can change only its revision after provisioning while still
    // advertising stable and echoing our current revision. That is an update
    // within discovery, not a new discovery/authentication session.
    let revision_only = session.have_peer
        && echoed
        && (be16(input, 15) & LOCAL_STABLE) != 0
        && local[0] == session.peer_local[0]
        && local[3..14] == session.peer_local[3..14];
    if (session.have_peer && local != &session.peer_local[..] && !revision_only)
        || (session.local_echoed
            && (remote.is_none() || !session.have_sent || remote != Some(&session.last_local[..])))
    {
        reset(session);
    }
    session.peer_local.copy_from_slice(local);
    session.have_peer = true;
    session.local_echoed = echoed;
    session.peer_flags = be16(input, 15);
    if let Some((start, size)) = extension {
        let extension = &input[start..start + size];
        if extension[1] as usize > 7 || session.local_echoed {
            let mut version = 0u8;
            // OLT advertisements contain any number of OUI/version tuples.
            let mut cursor = 7usize;
            while cursor + 4 <= extension[1] as usize {
                if ctc_oui(&extension[cursor..])
                    && extension[cursor + 3] <= 0x30
                    && extension[cursor + 3] > version
                {
                    version = extension[cursor + 3];
                }
                cursor += 4;
            }
            if extension[1] == 7 {
                version = extension[6];
            }
            if version != 0 {
                session.extension_oui.copy_from_slice(&extension[2..5]);
                session.extension_selected = extension[1] == 7;
                session.extension_advertised = extension[1] > 7;
                session.extension_version = version;
            }
        }
    }
    0
}

/// Copy a NUL-padded identity string right-aligned into a fixed-width field.
fn identity_field(output: &mut [u8], value: &[u8]) {
    let width = output.len();
    let strnlen = value.iter().position(|&byte| byte == 0).unwrap_or(value.len());
    let length = strnlen.min(width);
    output.fill(0);
    output[width - length..].copy_from_slice(&value[..length]);
}

fn receive_auth(
    session: &mut OamSession,
    identity: &OamIdentity,
    input: &[u8],
    output: &mut [u8; PON_OAM_FRAME_MAX],
) -> i32 {
    if input.len() < 25 {
        return -errno::EMSGSIZE;
    }
    let code = input[22];
    let size = be16(input, 23);
    // CTC field interoperability: 0101 encodes an implicit type1 challenge.
    if !(code == 1 && size == 0x0101) && size as usize > input.len() - 25 {
        return -errno::EMSGSIZE;
    }
    if code == 3 {
        if size != 0 {
            return -errno::EPROTO;
        }
        session.auth = AuthState::Accepted;
        session.auth_results = session.auth_results.wrapping_add(1);
        session.auth_successes = session.auth_successes.wrapping_add(1);
        return PON_OAM_HANDLED;
    }
    if code == 4 {
        if size != 1 {
            return -errno::EPROTO;
        }
        session.auth = AuthState::Rejected;
        session.auth_failure = input[25];
        session.auth_results = session.auth_results.wrapping_add(1);
        session.auth_failures = session.auth_failures.wrapping_add(1);
        return PON_OAM_HANDLED;
    }
    if code != 1 || (size != 1 && size != 0x0101) {
        return -errno::EPROTO;
    }
    let auth_type = if size == 0x0101 { 1 } else { input[25] };
    session.auth = AuthState::Challenge;
    session.auth_failure = 0;
    session.auth_challenges = session.auth_challenges.wrapping_add(1);
    output[21] = 5;
    output[22] = 2;
    if auth_type == 1 {
        if !identity.loid_configured {
            return -errno::ENOENT;
        }
        put_be16(output, 23, 37);
        output[25] = 1;
        identity_field(&mut output[26..50], &identity.loid);
        identity_field(&mut output[50..62], &identity.password);
        return 62;
    }
    put_be16(output, 23, 2);
    output[25] = 2;
    output[26] = 1; // Request the LOID type supported by this ONU.
    60
}

/// A zero width encodes 128 data bytes. Longer values repeat the descriptor,
/// as in the board's eponoamd:0x4162ec; the high bit denotes an indication.
fn variable_reply(
    output: &mut [u8; PON_OAM_FRAME_MAX],
    mut offset: usize,
    branch: u8,
    leaf: u16,
    data: Option<&[u8]>,
    indication: u8,
) -> i32 {
    let size = data.map_or(0, |value| value.len());
    let count = match data {
        Some(value) if !value.is_empty() => (value.len() + 127) / 128,
        _ => 1,
    };
    if offset + count * 4 + size > PON_OAM_FRAME_MAX {
        return -errno::EMSGSIZE;
    }
    let mut position = 0usize;
    loop {
        let chunk = if size - position > 128 {
            128
        } else {
            size - position
        };
        output[offset] = branch;
        offset += 1;
        put_be16(output, offset, leaf);
        offset += 2;
        output[offset] = match data {
            Some(_) => {
                if chunk == 128 {
                    0
                } else {
                    chunk as u8
                }
            }
            None => indication,
        };
        offset += 1;
        if let Some(value) = data {
            output[offset..offset + chunk].copy_from_slice(&value[position..position + chunk]);
            offset += chunk;
            position += chunk;
        }
        if position >= size {
            break;
        }
    }
    offset as i32
}

fn receive_variables(
    session: &OamSession,
    identity: &OamIdentity,
    input: &[u8],
    output: &mut [u8; PON_OAM_FRAME_MAX],
    set: bool,
    mut backend: Option<&mut (dyn OamParams + 'static)>,
) -> i32 {
    let length = input.len();
    let mut onu = [0u8; 54];
    let mut value = [0u8; PON_OAM_FRAME_MAX];
    let mut request = OamRequest {
        version: session.extension_version,
        branch: 0,
        leaf: 0,
        object: None,
        parameters: None,
    };
    let mut position = 22usize;
    let mut offset = 22usize;
    let mut variables = false;

    onu[..4].copy_from_slice(&identity.vendor);
    onu[4..8].copy_from_slice(&identity.model);
    onu[8..14].copy_from_slice(&identity.mac);
    identity_field(&mut onu[14..22], &identity.hardware);
    identity_field(&mut onu[22..38], &identity.software);
    identity_field(&mut onu[38..54], &identity.equipment);
    output[21] = if set { 4 } else { 2 };
    while position < length && input[position] != 0 {
        let mut data: Option<&[u8]> = None;
        let mut indication = 0x87u8;

        if position + 3 > length {
            return -errno::EMSGSIZE;
        }
        request.branch = input[position];
        request.leaf = be16(input, position + 1);
        let branch = request.branch;
        let leaf = request.leaf;
        if branch == 0x36 || branch == 0x37 {
            let width = if branch == 0x36 { 5usize } else { 8usize };
            if position + width > length || input[position + 3] as usize != width - 4 {
                return -errno::EPROTO;
            }
            if offset + width > PON_OAM_FRAME_MAX {
                return -errno::EMSGSIZE;
            }
            output[offset..offset + width].copy_from_slice(&input[position..position + width]);
            request.object = Some(&input[position..position + width]);
            offset += width;
            position += width;
            continue;
        }
        position += 3;
        request.parameters = None;
        if set {
            // These two actions have no width or data in the stock table.
            let no_data = (branch == 0xc9 && leaf == 1) || (branch == 9 && leaf == 0xb);
            let mut size = 0usize;
            if !no_data {
                loop {
                    if position == length || input[position] & 0x80 != 0 {
                        return -errno::EPROTO;
                    }
                    let chunk = if input[position] != 0 {
                        input[position] as usize
                    } else {
                        128
                    };
                    position += 1;
                    if position + chunk > length || size + chunk > value.len() {
                        return -errno::EMSGSIZE;
                    }
                    value[size..size + chunk].copy_from_slice(&input[position..position + chunk]);
                    size += chunk;
                    position += chunk;
                    if chunk != 128
                        || position + 3 >= length
                        || input[position] != branch
                        || be16(input, position + 1) != leaf
                    {
                        break;
                    }
                    position += 3;
                }
            }
            if let Some(params) = backend.as_deref_mut() {
                indication = params.set_parameter(&request, &value[..size]);
            }
        } else {
            // AlarmThreshold Get carries its two-byte alarm ID, not another
            // variable descriptor (stock eponoamd:0x417ba0).
            if branch == 0xc7 && leaf == 0x82 {
                if position + 3 > length || input[position] != 2 {
                    return -errno::EPROTO;
                }
                request.parameters = Some(&input[position + 1..position + 3]);
                position += 3;
            }
            if branch == 0xc7 && leaf == 1 {
                let size = if session.extension_version == 0x30 { 54 } else { 38 };
                data = Some(&onu[..size]);
            } else if branch == 0xc7 && leaf == 2 {
                // FirmwareVer is three version octets; the software identity
                // string belongs to ONU SN (stock eponoamd:0x41e518).
                data = Some(&identity.firmware);
            } else if let Some(params) = backend.as_deref_mut() {
                let result = params.get_parameter(&request, &mut value);
                if result >= 0 && (result as usize) <= value.len() {
                    data = Some(&value[..result as usize]);
                } else if result == -errno::EOPNOTSUPP {
                    indication = 0x86;
                }
            }
        }
        let result = variable_reply(output, offset, branch, leaf, data, indication);
        if result < 0 {
            return result;
        }
        offset = result as usize;
        variables = true;
    }
    if variables {
        offset.max(60) as i32
    } else {
        PON_OAM_IGNORED
    }
}

fn receive_churning(
    session: &mut OamSession,
    input: &[u8],
    output: &mut [u8; PON_OAM_FRAME_MAX],
    backend: Option<&mut (dyn OamParams + 'static)>,
) -> i32 {
    if input.len() < 24 || input[22] != 0 || input[23] > 1 {
        return -errno::EPROTO;
    }
    let Some(params) = backend else {
        return -errno::EOPNOTSUPP;
    };
    if session.key_index != input[23] {
        session.key_length = 0;
    }
    let size = params.churning_key(input[23] ^ 1, &mut session.key, session.key_length);
    if size < 0 {
        return size;
    }
    let size = (size as usize).min(9);
    session.key_index = input[23];
    session.key_length = size as u8;
    output[21] = 9;
    output[22] = 1;
    output[23] = input[23] ^ 1;
    output[24..24 + size].copy_from_slice(&session.key[..size]);
    60
}

/// Process one received OAM frame.
pub fn receive(
    session: &mut OamSession,
    identity: &OamIdentity,
    input: &[u8],
    output: &mut [u8; PON_OAM_FRAME_MAX],
    mut backend: Option<&mut (dyn OamParams + 'static)>,
) -> i32 {
    let length = input.len();
    if length < 18
        || length > PON_OAM_FRAME_MAX
        || input[12] != 0x88
        || input[13] != 9
        || input[14] != 3
    {
        return -errno::EPROTO;
    }
    session.rx_frames = session.rx_frames.wrapping_add(1);
    if input[17] == 0 {
        let result = receive_information(session, input);
        return if result < 0 { result } else { PON_OAM_HANDLED };
    }
    if input[17] != 0xfe {
        return PON_OAM_IGNORED;
    }
    if length < 22 {
        return -errno::EMSGSIZE;
    }
    if !ctc_oui(&input[18..]) || ![1u8, 3, 5, 9].contains(&input[21]) {
        return PON_OAM_IGNORED;
    }
    if !session.local_echoed {
        return -errno::EAGAIN;
    }
    ethernet_header(session, identity, output, 0xfe);
    output[18..21].copy_from_slice(&input[18..21]);
    let result = match input[21] {
        5 => receive_auth(session, identity, input, output),
        9 => receive_churning(session, input, output, backend.as_deref_mut()),
        1 => receive_variables(session, identity, input, output, false, backend.as_deref_mut()),
        _ => receive_variables(session, identity, input, output, true, backend.as_deref_mut()),
    };
    if result > PON_OAM_IGNORED {
        session.extension_selected = true;
        session.extension_oui.copy_from_slice(&input[18..21]);
    }
    result
}
