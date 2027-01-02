// SPDX-License-Identifier: GPL-2.0-only
// Standard OMCI engine from PonWrt; RTL9617C integration is kept at this boundary.
//
// Native Rust callers (`pon-omcid`) use the safe `Agent` methods below. The
// `#[no_mangle] extern "C"` functions at the bottom preserve the original C ABI
// (`src/pon-omci.h`, staticlib `libtyfza1_omci.a`) so existing C host harnesses
// keep validating the same engine and struct layout.
#![allow(dead_code)]

mod config;
mod mib;
mod protocol;
mod provisioning;
mod schema;
mod security;
mod wire;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ffi::c_void;
use std::slice;

use config::IdentityConfig;
use mib::Mib;
use protocol::{Request, Response};

#[repr(C)]
#[derive(Clone)]
pub struct Identity {
    pub serial: [u8; 8],
    pub equipment: [u8; 20],
    pub hardware: [u8; 14],
    pub software: [u8; 14],
    pub loid: [u8; 24],
    pub password: [u8; 12],
    pub operator: [u8; 4],
    pub psk: [u8; 16],
    pub has_psk: u8,
    pub omcc_version: u8,
    pub disable_enhanced_security: u8,
}

impl Default for Identity {
    fn default() -> Self {
        Identity {
            serial: [0; 8],
            equipment: [0; 20],
            hardware: [0; 14],
            software: [0; 14],
            loid: [0; 24],
            password: [0; 12],
            operator: [0; 4],
            psk: [0; 16],
            has_psk: 0,
            omcc_version: 0,
            disable_enhanced_security: 0,
        }
    }
}

pub struct Agent {
    mib: Mib,
    led_auth: u8,
    cache: VecDeque<(Vec<u8>, Response)>,
    notifications: VecDeque<Vec<u8>>,
}

impl Agent {
    pub fn new(identity: &Identity) -> Agent {
        let identity = IdentityConfig {
            omcc_version: if identity.omcc_version == 0 { 0xb0 } else { identity.omcc_version },
            disable_enhanced_security: identity.disable_enhanced_security != 0,
            vendor_id: identity.serial[..4].to_vec(),
            equipment_id: identity.equipment.to_vec(),
            hardware_version: identity.hardware.to_vec(),
            software_version: identity.software.to_vec(),
            loid: identity.loid.to_vec(),
            loid_password: identity.password.to_vec(),
            operator_id: identity.operator.to_vec(),
            serial_number: identity.serial.to_vec(),
            psk: (identity.has_psk != 0).then_some(identity.psk),
        };
        Agent {
            mib: Mib::from_identity(&identity),
            led_auth: 0,
            cache: VecDeque::new(),
            notifications: VecDeque::new(),
        }
    }

    /// Forget the authentication result, replay cache and notifications for a
    /// new line/registration session.
    pub fn epoch(&mut self) {
        self.led_auth = 0;
        self.cache.clear();
        self.notifications.clear();
        self.mib.reset_security_session();
    }

    pub fn led_auth(&self) -> u8 {
        self.led_auth
    }

    pub fn broadcast(&self, data: &[u8], row: &mut [u8]) -> i32 {
        // The daemon programs the key before dispatch; a cached reply must also skip that write.
        if self.cache.iter().any(|(key, _)| key == data) { return 0; }
        let Ok(request) = Request::parse(data) else { return 0; };
        if self.mib.enhanced_security_enabled() && request.action == protocol::ACTION_SET
            && request.class_id == schema::CLASS_ENHANCED_SECURITY_CONTROL
            && request.entity_id == 0 && request.attribute_mask == 0x0020 && request.content.len() >= 18 {
            return copy_out(&request.content[..18], row).min(1);
        }
        0
    }

    pub fn dispatch(&mut self, data: &[u8], output: &mut [u8], backend_result: i32) -> i32 {
        let request = match Request::parse(data) {
            Ok(request) => request,
            Err(_) => return -74,
        };
        if backend_result < 0 {
            let response = Response::new(&request, 1);
            return copy_out(response.as_bytes(), output);
        }
        let response = if let Some((_, response)) = self.cache.iter().find(|(key, _)| key == data) {
            response.clone()
        } else {
            let response = if matches!(request.action, protocol::ACTION_CREATE | protocol::ACTION_DELETE |
                protocol::ACTION_SET | protocol::ACTION_SET_TABLE | protocol::ACTION_MIB_RESET) {
                let mut candidate = self.mib.clone();
                let response = candidate.dispatch(&request);
                if response.as_bytes().len() > output.len() { return -28; }
                if response.result() == Some(protocol::RESULT_SUCCESS) {
                    if candidate.update_queue_bindings(&request).is_err() || paths_bytes(&candidate).is_err() {
                        let response = Response::new(&request, 1);
                        return copy_out(response.as_bytes(), output);
                    }
                    self.mib = candidate;
                    self.update_led_auth(&request);
                }
                response
            } else if output.len() >= match request.encoding {
                protocol::Encoding::Baseline => protocol::BASELINE_LEN,
                protocol::Encoding::Extended => protocol::EXTENDED_MAX_PDU_LEN,
            } {
                self.mib.dispatch(&request)
            } else {
                let mut candidate = self.mib.clone();
                let response = candidate.dispatch(&request);
                if response.as_bytes().len() > output.len() { return -28; }
                self.mib = candidate;
                response
            };
            if request.action == protocol::ACTION_MIB_RESET {
                self.cache.clear();
                self.notifications.clear();
            }
            if self.cache.len() == 32 { self.cache.pop_front(); }
            self.cache.push_back((data.to_vec(), response.clone()));
            response
        };
        copy_out(response.as_bytes(), output)
    }

    /// Dispatch a request and, for successful mutations, run `apply` with the
    /// new business-path snapshot before the MIB/reply is committed.
    pub fn dispatch_apply<F: FnMut(&[u8]) -> i32>(
        &mut self,
        frame: &[u8],
        output: &mut [u8],
        backend_result: &mut i32,
        mut apply: F,
    ) -> i32 {
        let request = match Request::parse(frame) {
            Ok(request) => request,
            Err(_) => return -74,
        };
        if *backend_result < 0 || self.cache.iter().any(|(key, _)| key == frame)
            || !matches!(request.action, protocol::ACTION_CREATE | protocol::ACTION_DELETE |
                protocol::ACTION_SET | protocol::ACTION_SET_TABLE | protocol::ACTION_MIB_RESET) {
            return self.dispatch(frame, output, *backend_result);
        }
        let mut candidate = self.mib.clone();
        let response = candidate.dispatch(&request);
        if response.as_bytes().len() > output.len() { return -28; }
        if response.result() == Some(protocol::RESULT_SUCCESS) {
            *backend_result = match candidate.update_queue_bindings(&request).and_then(|_| paths_bytes(&candidate)) {
                Ok(paths) => apply(&paths),
                Err(error) => error,
            };
            if *backend_result < 0 {
                let response = Response::new(&request, 1);
                return copy_out(response.as_bytes(), output);
            }
            // Commit the MIB, reply cache and notifications only after hardware accepts it.
            self.mib = candidate;
            self.update_led_auth(&request);
        }
        // Dispatch against the committed MIB would execute the mutation twice.
        if request.action == protocol::ACTION_MIB_RESET {
            self.cache.clear();
            self.notifications.clear();
        }
        if self.cache.len() == 32 { self.cache.pop_front(); }
        self.cache.push_back((frame.to_vec(), response.clone()));
        copy_out(response.as_bytes(), output)
    }

    /// Next pending Class 332 master session key (MSK), if any.
    pub fn session_key(&mut self) -> Option<[u8; 16]> {
        let key = self.mib.take_pending_master_session_key()?;
        let mut session_key = [0u8; 16];
        let length = key.len().min(16);
        session_key[..length].copy_from_slice(&key[..length]);
        Some(session_key)
    }

    pub fn key_complete(&mut self, installed: bool) {
        self.mib.complete_master_session_key_install(installed);
    }

    pub fn notification(&mut self, output: &mut [u8]) -> i32 {
        if output.len() < protocol::BASELINE_LEN { return -28; }
        for change in self.mib.take_attribute_value_changes() {
            if let Ok(response) = Response::attribute_value_change(0, change.class_id,
                change.entity_id, change.attribute_mask, &change.value) {
                self.notifications.push_back(response.as_bytes().to_vec());
            }
        }
        match self.notifications.pop_front() {
            Some(bytes) => copy_out(&bytes, output),
            None => 0,
        }
    }

    pub fn paths(&self, output: &mut [u8]) -> i32 {
        let bytes = match paths_bytes(&self.mib) {
            Ok(bytes) => bytes,
            Err(error) => return error,
        };
        copy_out(&bytes, output)
    }

    fn update_led_auth(&mut self, request: &Request<'_>) {
        if request.action == protocol::ACTION_SET && request.class_id == schema::CLASS_CTC_LOID_AUTH
            && request.entity_id == 0 && request.attribute_mask & 0x1000 != 0 {
            self.led_auth = self.mib.loid_auth_status();
        }
    }
}

fn copy_out(bytes: &[u8], output: &mut [u8]) -> i32 {
    if bytes.len() > output.len() { return -28; }
    output[..bytes.len()].copy_from_slice(bytes);
    bytes.len() as i32
}

unsafe fn write_raw(bytes: &[u8], output: *mut u8, capacity: usize) -> i32 {
    if bytes.len() > capacity { return -28; }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len());
    bytes.len() as i32
}

fn paths_bytes(mib: &Mib) -> Result<Vec<u8>, i32> {
    let snapshot = mib.provisioning_snapshot();
    let paths = snapshot.data_paths;
    if paths.len() > 248 { return Err(-28); }
    let profiles: Vec<_> = snapshot.vlan_profiles.into_iter().filter(|profile|
        paths.iter().any(|path| path.vlan_profiles.contains(&Some(profile.entity_id)))).collect();
    if profiles.iter().any(|profile| profile.rows.len() > 32) { return Err(-28); }
    let graph = mib.data_path_graph();
    let entity = |class, id| graph.entities.iter().find(|e| e.class_id == class && e.entity_id == id);
    fn attribute(e: &provisioning::DataPathEntity, index: u8) -> Option<&[u8]> {
        e.attributes.iter().find(|a| a.index == index).map(|a| a.value.as_slice())
    }
    let word = |e: &provisioning::DataPathEntity, index| attribute(e, index)
        .map(|value| u16::from_be_bytes([value[0], value[1]]));
    let ctp = |gem: u16| graph.entities.iter().find(|e| e.class_id == schema::CLASS_GEM_PORT_NETWORK_CTP
        && word(e, 1) == Some(gem));
    let mut active = BTreeSet::new();
    for &binding in graph.gem_queue_bindings.values() { active.insert(binding); }
    for &id in &graph.configured_queues {
        if graph.gem_queue_bindings.values().any(|binding| binding.0 == id) { continue; }
        let queue = entity(schema::CLASS_PRIORITY_QUEUE, id).ok_or(-22)?;
        let related = attribute(queue, 6).ok_or(-22)?;
        active.insert((id, u16::from_be_bytes([related[0], related[1]])));
    }
    // The original wrapper activates only queues referenced by GEMs or explicitly set by the OLT.
    let mut groups = BTreeMap::<u16, Vec<(u16, u16, u8)>>::new();
    for (id, owner) in active {
        let queue = entity(schema::CLASS_PRIORITY_QUEUE, id).ok_or(-22)?;
        let related = attribute(queue, 6).ok_or(-22)?;
        let priority = u16::from_be_bytes([related[2], related[3]]);
        let scheduler = word(queue, 7).ok_or(-22)?;
        let policy = if scheduler & 0x8000 != 0 {
            let scheduler = entity(schema::CLASS_TRAFFIC_SCHEDULER, scheduler).ok_or(-22)?;
            attribute(scheduler, 3).ok_or(-22)?[0]
        } else {
            attribute(entity(schema::CLASS_TCONT, owner).ok_or(-22)?, 3).ok_or(-22)?[0]
        };
        if !(0x8000..0x801f).contains(&owner) { return Err(-22); }
        let weight = if policy == 2 {
            let weight = attribute(queue, 8).ok_or(-22)?[0];
            if weight == 0 { return Err(-22); }
            weight
        } else { 0 };
        groups.entry(owner).or_default().push((id, priority, weight));
    }
    let mut mapping = BTreeMap::<(u16, u16), u8>::new();
    let mut weights = BTreeMap::<u16, [u8; 8]>::new();
    for (owner, mut queues) in groups {
        // libomci_mib.so:0x19aa8: WRR first; SP priority descending; equal SP priority by ME ID.
        queues.sort_by(|a, b| match (a.2 != 0, b.2 != 0) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            (false, false) => b.1.cmp(&a.1).then(a.0.cmp(&b.0)),
            (true, true) => std::cmp::Ordering::Equal,
        });
        let weighted = queues.iter().filter(|queue| queue.2 != 0).count();
        // PVT queues 0 and 1 share their SP/WRR selection; reserve an unused WRR partner.
        let partner = usize::from(weighted == 1);
        if queues.len() + partner > 8 { return Err(-28); }
        let mut table = [0; 8];
        for (rank, (id, _, weight)) in queues.into_iter().enumerate() {
            let slot = rank + if rank >= weighted { partner } else { 0 };
            mapping.insert((id, owner), slot as u8);
            table[slot] = weight;
        }
        if partner != 0 { table[1] = table[0]; }
        weights.insert(owner, table);
    }
    let mut active_tconts = BTreeSet::new();
    let ranged = paths.iter().any(|p| p.multicast_range.is_some());
    let mut bytes = Vec::with_capacity(12 + paths.len() * (if ranged { 58 } else { 50 }) + profiles.len() * 544 + 31 * 12);
    bytes.extend_from_slice(&(if ranged { 5u16 } else { 4u16 }).to_le_bytes());
    bytes.extend_from_slice(&(paths.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&(profiles.len() as u16).to_le_bytes());
    bytes.extend_from_slice(&[0; 6]);
    for path in paths {
        let mut alloc_id = path.alloc_id;
        let mut tcont = 0;
        let mut queue = 0;
        let mut encrypted = 0;
        if let Some(ctp) = ctp(path.gem_id) {
            if !path.multicast && path.pbit_mask != 0 {
                let binding = graph.gem_queue_bindings[&ctp.entity_id];
                let owner = binding.1;
                let slot = mapping[&binding];
                alloc_id = word(entity(schema::CLASS_TCONT, owner).ok_or(-22)?, 1).ok_or(-22)?;
                if alloc_id == u16::MAX { return Err(-22); }
                tcont = owner - 0x8000 + 1;
                queue = slot;
                active_tconts.insert(owner);
            }
            if let Some(value) = attribute(ctp, 10) { encrypted = u8::from(value[0] == 1); }
        }
        bytes.extend_from_slice(&alloc_id.to_le_bytes());
        bytes.extend_from_slice(&path.gem_id.to_le_bytes());
        bytes.extend_from_slice(&path.vlan_id.to_le_bytes());
        bytes.push(path.pbit_mask);
        // V5 kind 2 keeps IPv6 on the primary multicast CTP while filtering IPv4.
        bytes.push(if path.multicast_range.is_some_and(|r| r.primary) { 2 } else { u8::from(path.multicast) });
        bytes.push(queue);
        bytes.push(encrypted);
        bytes.extend_from_slice(&tcont.to_le_bytes());
        bytes.push(path.downstream_pbits);
        for id in path.vlan_profiles {
            let index = id.and_then(|id| profiles.iter().position(|profile| profile.entity_id == id))
                .map(|index| index as u16).unwrap_or(u16::MAX);
            bytes.extend_from_slice(&index.to_le_bytes());
        }
        bytes.push(path.vlan_exclude);
        bytes.push(path.unmarked_mode);
        bytes.push(path.default_priority);
        bytes.extend_from_slice(&path.mapper_dscp);
        if ranged {
            let (start, end) = path.multicast_range.map_or((0, 0), |r| (r.first, r.last));
            bytes.extend_from_slice(&start.to_le_bytes());
            bytes.extend_from_slice(&end.to_le_bytes());
        }
    }
    for profile in profiles {
        bytes.extend_from_slice(&profile.entity_id.to_le_bytes());
        bytes.extend_from_slice(&profile.input_tpid.to_le_bytes());
        bytes.extend_from_slice(&profile.output_tpid.to_le_bytes());
        bytes.push(profile.downstream_mode);
        bytes.push(profile.rows.len() as u8);
        bytes.extend_from_slice(&profile.dscp);
        for row in profile.rows { bytes.extend_from_slice(&row); }
    }
    let mut schedulers = 0u16;
    for owner in active_tconts {
        let table = weights[&owner];
        if table == [0; 8] { continue; }
        bytes.extend_from_slice(&(owner - 0x8000 + 1).to_le_bytes());
        bytes.extend_from_slice(&[0; 2]);
        bytes.extend_from_slice(&table);
        schedulers += 1;
    }
    bytes[6..8].copy_from_slice(&schedulers.to_le_bytes());
    let length = bytes.len() as u32;
    bytes[8..12].copy_from_slice(&length.to_le_bytes());
    Ok(bytes)
}

#[no_mangle]
pub unsafe extern "C" fn tyfza1_omci_new(identity: &Identity) -> *mut Agent {
    Box::into_raw(Box::new(Agent::new(identity)))
}

#[no_mangle]
pub unsafe extern "C" fn tyfza1_omci_free(agent: *mut Agent) {
    drop(Box::from_raw(agent));
}

#[no_mangle]
pub extern "C" fn tyfza1_omci_epoch(agent: &mut Agent) {
    agent.epoch();
}

#[no_mangle]
pub extern "C" fn tyfza1_omci_led_auth(agent: &Agent) -> u8 {
    agent.led_auth()
}

#[no_mangle]
pub unsafe extern "C" fn tyfza1_omci_broadcast(
    agent: &Agent, data: *const u8, length: usize, row: *mut u8, capacity: usize,
) -> i32 {
    let data = slice::from_raw_parts(data, length);
    let row = slice::from_raw_parts_mut(row, capacity);
    agent.broadcast(data, row)
}

#[no_mangle]
pub unsafe extern "C" fn tyfza1_omci_dispatch(
    agent: &mut Agent, data: *const u8, length: usize, output: *mut u8, capacity: usize, backend_result: i32,
) -> i32 {
    let data = slice::from_raw_parts(data, length);
    let output = slice::from_raw_parts_mut(output, capacity);
    agent.dispatch(data, output, backend_result)
}

#[no_mangle]
pub unsafe extern "C" fn tyfza1_omci_dispatch_apply(
    agent: &mut Agent, data: *const u8, length: usize, output: *mut u8, capacity: usize, backend_result: &mut i32,
    apply: unsafe extern "C" fn(*mut c_void, *const u8, usize) -> i32,
    context: *mut c_void,
) -> i32 {
    let frame = slice::from_raw_parts(data, length);
    let output = slice::from_raw_parts_mut(output, capacity);
    agent.dispatch_apply(frame, output, backend_result, |paths| apply(context, paths.as_ptr(), paths.len()))
}

#[no_mangle]
pub unsafe extern "C" fn tyfza1_omci_session_key(agent: &mut Agent, output: *mut u8, capacity: usize) -> i32 {
    if capacity < 16 { return -28; }
    match agent.mib.take_pending_master_session_key() {
        Some(key) => write_raw(&key, output, capacity).min(1),
        None => 0,
    }
}

#[no_mangle]
pub extern "C" fn tyfza1_omci_key_complete(agent: &mut Agent, installed: bool) {
    agent.key_complete(installed);
}

#[no_mangle]
pub unsafe extern "C" fn tyfza1_omci_notification(agent: &mut Agent, output: *mut u8, capacity: usize) -> i32 {
    if capacity < protocol::BASELINE_LEN { return -28; }
    for change in agent.mib.take_attribute_value_changes() {
        if let Ok(response) = Response::attribute_value_change(0, change.class_id,
            change.entity_id, change.attribute_mask, &change.value) {
            agent.notifications.push_back(response.as_bytes().to_vec());
        }
    }
    match agent.notifications.pop_front() {
        Some(bytes) => write_raw(&bytes, output, capacity),
        None => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyfza1_omci_paths(agent: &Agent, output: *mut u8, capacity: usize) -> i32 {
    let bytes = match paths_bytes(&agent.mib) {
        Ok(bytes) => bytes,
        Err(error) => return error,
    };
    write_raw(&bytes, output, capacity)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The C tests embed `struct omci_identity` from `src/pon-omci.h`; keep the
    /// Rust layout byte-identical (all fields are byte arrays/integers, align 1).
    #[test]
    fn c_identity_layout_matches_header() {
        assert_eq!(std::mem::size_of::<Identity>(), 115);
        assert_eq!(std::mem::offset_of!(Identity, serial), 0);
        assert_eq!(std::mem::offset_of!(Identity, equipment), 8);
        assert_eq!(std::mem::offset_of!(Identity, hardware), 28);
        assert_eq!(std::mem::offset_of!(Identity, software), 42);
        assert_eq!(std::mem::offset_of!(Identity, loid), 56);
        assert_eq!(std::mem::offset_of!(Identity, password), 80);
        assert_eq!(std::mem::offset_of!(Identity, operator), 92);
        assert_eq!(std::mem::offset_of!(Identity, psk), 96);
        assert_eq!(std::mem::offset_of!(Identity, has_psk), 112);
        assert_eq!(std::mem::offset_of!(Identity, omcc_version), 113);
        assert_eq!(std::mem::offset_of!(Identity, disable_enhanced_security), 114);
    }
}
