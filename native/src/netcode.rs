use crate::data::FighterId;
use crate::fighter::FighterInput;
use crate::sim::{SimEvent, SimState};
use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::time::Instant;

const MAX_ROLLBACK: u32 = 8;
const SNAPSHOT_RING: usize = 16;
const REDUNDANT_INPUTS: usize = 8;

const TAG_HANDSHAKE_REQ: u8 = 1;
const TAG_HANDSHAKE_ACK: u8 = 2;
const TAG_INPUT: u8 = 3;
const TAG_PING: u8 = 4;
const TAG_PONG: u8 = 5;
const TAG_REMATCH: u8 = 6;

fn fid_to_u8(id: FighterId) -> u8 {
    match id {
        FighterId::Ippo => 0,
        FighterId::Miyata => 1,
        FighterId::Mashiba => 2,
        FighterId::Sendo => 3,
        FighterId::Volg => 4,
        FighterId::Takamura => 5,
    }
}

fn u8_to_fid(v: u8) -> FighterId {
    match v {
        1 => FighterId::Miyata,
        2 => FighterId::Mashiba,
        3 => FighterId::Sendo,
        4 => FighterId::Volg,
        5 => FighterId::Takamura,
        _ => FighterId::Ippo,
    }
}

/// Self-contained GGPO-style UDP Rollback Netcode engine (zero external server required!).
pub struct RollbackSession {
    socket: UdpSocket,
    pub peer: Option<SocketAddr>,
    pub is_host: bool,
    pub connected: bool,
    pub local_id: FighterId,
    pub remote_id: FighterId,
    pub input_delay: u32,

    pub sim: SimState,
    snapshots: Vec<Option<(u32, SimState)>>,
    local_inputs: HashMap<u32, u16>,
    remote_inputs: HashMap<u32, u16>,
    predicted_remote: HashMap<u32, u16>,
    local_checksums: HashMap<u32, u32>,

    confirmed_frame: u32,
    remote_latest_frame: u32,
    last_remote_bits: u16,

    start_time: Instant,
    last_ping_sent_ms: u32,
    last_handshake_ms: u32,
    last_recv_ms: u32,

    pub ping_ms: u32,
    pub last_rollback_frames: u32,
    pub desync_detected: bool,
    pub local_rematch: bool,
    pub remote_rematch: bool,
    pub last_p1_bits: u16,
    pub last_p2_bits: u16,
}

impl RollbackSession {
    pub fn host(port: u16, local_id: FighterId, input_delay: u32) -> Result<Self, String> {
        let bind_addr = format!("0.0.0.0:{port}");
        let socket = UdpSocket::bind(&bind_addr)
            .map_err(|e| format!("Failed to bind UDP port {port}: {e}"))?;
        socket
            .set_nonblocking(true)
            .map_err(|e| format!("Failed to set nonblocking: {e}"))?;
        Ok(Self::from_socket(socket, None, true, local_id, input_delay.min(4)))
    }

    pub fn join(remote_addr: &str, local_id: FighterId, input_delay: u32) -> Result<Self, String> {
        let peer: SocketAddr = remote_addr
            .parse()
            .map_err(|e| format!("Invalid IP:PORT '{remote_addr}': {e}"))?;
        let socket = UdpSocket::bind("0.0.0.0:0")
            .map_err(|e| format!("Failed to bind local UDP socket: {e}"))?;
        socket
            .set_nonblocking(true)
            .map_err(|e| format!("Failed to set nonblocking: {e}"))?;
        let sess = Self::from_socket(socket, Some(peer), false, local_id, input_delay.min(4));
        sess.send_handshake(TAG_HANDSHAKE_REQ);
        Ok(sess)
    }

    fn from_socket(
        socket: UdpSocket,
        peer: Option<SocketAddr>,
        is_host: bool,
        local_id: FighterId,
        input_delay: u32,
    ) -> Self {
        let mut local_inputs = HashMap::new();
        let mut remote_inputs = HashMap::new();
        // Pre-seed initial delay frames with neutral input so both peers start identically
        for f in 0..input_delay {
            local_inputs.insert(f, 0);
            remote_inputs.insert(f, 0);
        }
        Self {
            socket,
            peer,
            is_host,
            connected: false,
            local_id,
            remote_id: FighterId::Miyata,
            input_delay,
            sim: SimState::new(local_id, FighterId::Miyata),
            snapshots: vec![None; SNAPSHOT_RING],
            local_inputs,
            remote_inputs,
            predicted_remote: HashMap::new(),
            local_checksums: HashMap::new(),
            confirmed_frame: 0,
            remote_latest_frame: 0,
            last_remote_bits: 0,
            start_time: Instant::now(),
            last_ping_sent_ms: 0,
            last_handshake_ms: 0,
            last_recv_ms: 0,
            ping_ms: 0,
            last_rollback_frames: 0,
            desync_detected: false,
            local_rematch: false,
            remote_rematch: false,
            last_p1_bits: 0,
            last_p2_bits: 0,
        }
    }

    fn now_ms(&self) -> u32 {
        self.start_time.elapsed().as_millis() as u32
    }

    pub fn elapsed_secs(&self) -> u32 {
        self.now_ms() / 1000
    }

    /// Client join times out after 10 seconds with no handshake reply
    pub fn join_timed_out(&self) -> bool {
        !self.connected && !self.is_host && self.now_ms() >= 10_000
    }

    /// Active match peer timeout if silent for >8 seconds
    pub fn peer_timed_out(&self) -> bool {
        self.connected && self.now_ms().saturating_sub(self.last_recv_ms) >= 8_000
    }

    fn send_handshake(&self, tag: u8) {
        if let Some(peer) = self.peer {
            let pkt = [tag, fid_to_u8(self.local_id), self.input_delay as u8];
            let _ = self.socket.send_to(&pkt, peer);
        }
    }

    fn send_ping(&mut self) {
        if let Some(peer) = self.peer {
            let ms = self.now_ms();
            let mut pkt = [0u8; 5];
            pkt[0] = TAG_PING;
            pkt[1..5].copy_from_slice(&ms.to_be_bytes());
            let _ = self.socket.send_to(&pkt, peer);
            self.last_ping_sent_ms = ms;
        }
    }

    fn send_inputs(&self, latest_frame: u32) {
        let Some(peer) = self.peer else { return };
        let count = REDUNDANT_INPUTS.min((latest_frame + 1) as usize);
        let mut pkt = Vec::with_capacity(18 + count * 2);
        pkt.push(TAG_INPUT);
        pkt.extend_from_slice(&latest_frame.to_be_bytes());
        pkt.extend_from_slice(&self.confirmed_frame.to_be_bytes());

        // Attach last verified checksum every 30 frames
        let chk_frame = (self.confirmed_frame / 30) * 30;
        let chk_val = self.local_checksums.get(&chk_frame).copied().unwrap_or(0);
        pkt.extend_from_slice(&chk_frame.to_be_bytes());
        pkt.extend_from_slice(&chk_val.to_be_bytes());
        pkt.push(count as u8);

        for i in 0..count {
            let f = latest_frame.saturating_sub(i as u32);
            let bits = self.local_inputs.get(&f).copied().unwrap_or(0);
            pkt.extend_from_slice(&bits.to_be_bytes());
        }
        let _ = self.socket.send_to(&pkt, peer);
    }

    pub fn cycle_local_fighter(&mut self) {
        self.local_id = match self.local_id {
            FighterId::Ippo => FighterId::Miyata,
            FighterId::Miyata => FighterId::Mashiba,
            FighterId::Mashiba => FighterId::Sendo,
            FighterId::Sendo => FighterId::Volg,
            FighterId::Volg => FighterId::Takamura,
            FighterId::Takamura => FighterId::Ippo,
        };
    }

    pub fn request_rematch(&mut self) {
        self.local_rematch = true;
        if let Some(peer) = self.peer {
            let _ = self.socket.send_to(&[TAG_REMATCH, fid_to_u8(self.local_id)], peer);
        }
    }

    /// Poll non-blocking UDP socket; returns true on the exact frame connection or rematch completes!
    pub fn poll_network(&mut self) -> bool {
        let mut just_connected = false;
        let now = self.now_ms();

        // Keep retrying handshake until connected
        if !self.connected && !self.is_host && now.saturating_sub(self.last_handshake_ms) >= 250 {
            self.send_handshake(TAG_HANDSHAKE_REQ);
            self.last_handshake_ms = now;
        }
        // Keep retrying rematch signal until both peers agree
        if self.connected && self.local_rematch && !self.remote_rematch && now.saturating_sub(self.last_handshake_ms) >= 250 {
            if let Some(peer) = self.peer {
                let _ = self.socket.send_to(&[TAG_REMATCH, fid_to_u8(self.local_id)], peer);
            }
            self.last_handshake_ms = now;
        }
        if self.connected && now.saturating_sub(self.last_ping_sent_ms) >= 500 {
            self.send_ping();
        }

        let mut buf = [0u8; 256];
        while let Ok((len, src)) = self.socket.recv_from(&mut buf) {
            if len == 0 {
                continue;
            }
            self.last_recv_ms = now;
            match buf[0] {
                TAG_HANDSHAKE_REQ if len >= 3 && self.is_host => {
                    self.peer = Some(src);
                    self.remote_id = u8_to_fid(buf[1]);
                    self.input_delay = self.input_delay.max(buf[2] as u32).min(4);
                    if !self.connected {
                        self.connected = true;
                        just_connected = true;
                        self.init_match_sim();
                    }
                    self.send_handshake(TAG_HANDSHAKE_ACK);
                }
                TAG_HANDSHAKE_ACK if len >= 3 && !self.is_host => {
                    self.remote_id = u8_to_fid(buf[1]);
                    self.input_delay = (buf[2] as u32).min(4);
                    if !self.connected {
                        self.connected = true;
                        just_connected = true;
                        self.init_match_sim();
                    }
                }
                TAG_PING if len >= 5 => {
                    let mut resp = [0u8; 5];
                    resp[0] = TAG_PONG;
                    resp[1..5].copy_from_slice(&buf[1..5]);
                    let _ = self.socket.send_to(&resp, src);
                }
                TAG_PONG if len >= 5 => {
                    let sent = u32::from_be_bytes([buf[1], buf[2], buf[3], buf[4]]);
                    self.ping_ms = now.saturating_sub(sent);
                }
                TAG_REMATCH if len >= 2 && self.connected => {
                    self.remote_id = u8_to_fid(buf[1]);
                    self.remote_rematch = true;
                    if self.local_rematch {
                        if let Some(peer) = self.peer {
                            let _ = self.socket.send_to(&[TAG_REMATCH, fid_to_u8(self.local_id)], peer);
                        }
                    }
                }
                TAG_INPUT if len >= 18 && self.connected => {
                    let latest_f = u32::from_be_bytes([buf[1], buf[2], buf[3], buf[4]]);
                    let chk_f = u32::from_be_bytes([buf[9], buf[10], buf[11], buf[12]]);
                    let chk_v = u32::from_be_bytes([buf[13], buf[14], buf[15], buf[16]]);
                    let count = buf[17] as usize;

                    if chk_f > 0 && chk_v != 0 {
                        if let Some(&local_v) = self.local_checksums.get(&chk_f) {
                            if local_v != chk_v {
                                if !self.desync_detected {
                                    self.dump_desync_log(chk_f, local_v, chk_v);
                                }
                                self.desync_detected = true;
                            }
                        }
                    }

                    if latest_f > self.remote_latest_frame {
                        self.remote_latest_frame = latest_f;
                    }
                    for i in 0..count {
                        let off = 18 + i * 2;
                        if off + 1 >= len {
                            break;
                        }
                        let f = latest_f.saturating_sub(i as u32);
                        let bits = u16::from_be_bytes([buf[off], buf[off + 1]]);
                        self.remote_inputs.entry(f).or_insert(bits);
                        if f == latest_f {
                            self.last_remote_bits = bits;
                        }
                    }
                }
                _ => {}
            }
        }
        if self.connected && self.local_rematch && self.remote_rematch {
            self.local_rematch = false;
            self.remote_rematch = false;
            self.init_match_sim();
            just_connected = true;
        }
        just_connected
    }

    fn init_match_sim(&mut self) {
        let (p1_id, p2_id) = if self.is_host {
            (self.local_id, self.remote_id)
        } else {
            (self.remote_id, self.local_id)
        };
        self.sim = SimState::new(p1_id, p2_id);
        self.snapshots = vec![None; SNAPSHOT_RING];
        self.local_inputs.clear();
        self.remote_inputs.clear();
        self.predicted_remote.clear();
        self.local_checksums.clear();
        for f in 0..self.input_delay {
            self.local_inputs.insert(f, 0);
            self.remote_inputs.insert(f, 0);
        }
        self.confirmed_frame = 0;
        self.remote_latest_frame = 0;
        self.desync_detected = false;
    }

    /// GGPO clock sync: pause 1 tick if local client drifts >3 frames ahead of remote!
    pub fn should_throttle(&self) -> bool {
        self.connected && self.sim.frame > self.remote_latest_frame + MAX_ROLLBACK.min(4)
    }

    /// Core Rollback + Advance tick (called at 60Hz)
    pub fn advance_frame(&mut self, local_bits: u16) -> Vec<SimEvent> {
        self.poll_network();
        if !self.connected {
            return Vec::new();
        }

        // 1. Store local input at frame + input_delay and send redundant sliding window
        let send_frame = self.sim.frame + self.input_delay;
        self.local_inputs.insert(send_frame, local_bits);
        self.send_inputs(send_frame);

        // 2. Detect earliest misprediction in (confirmed_frame..self.sim.frame)
        let mut rollback_to: Option<u32> = None;
        let current_f = self.sim.frame;
        let scan_start = current_f.saturating_sub(MAX_ROLLBACK).max(self.confirmed_frame);
        for f in scan_start..current_f {
            if let Some(&actual) = self.remote_inputs.get(&f) {
                if let Some(&pred) = self.predicted_remote.get(&f) {
                    if actual != pred {
                        rollback_to = Some(f);
                        break;
                    }
                }
            }
        }

        // 3. Perform Rollback + Silent Resimulation if mispredicted!
        if let Some(rb_frame) = rollback_to {
            let slot = (rb_frame as usize) % SNAPSHOT_RING;
            if let Some((snap_f, snap_state)) = &self.snapshots[slot] {
                if *snap_f == rb_frame {
                    self.sim = snap_state.clone();
                    self.last_rollback_frames = current_f.saturating_sub(rb_frame);
                    while self.sim.frame < current_f {
                        let f = self.sim.frame;
                        let snap_slot = (f as usize) % SNAPSHOT_RING;
                        self.snapshots[snap_slot] = Some((f, self.sim.clone()));
                        let (p1_b, p2_b) = self.inputs_for_frame(f);
                        let _ = self.sim.step(p1_b, p2_b); // Silent resimulation (no double SFX/FX!)
                        if f % 30 == 0 && self.remote_inputs.contains_key(&f) {
                            self.local_checksums.insert(f, self.sim.checksum());
                        }
                    }
                }
            }
        } else {
            self.last_rollback_frames = 0;
        }

        // Advance confirmed_frame watermark
        while self.remote_inputs.contains_key(&self.confirmed_frame)
            && self.local_inputs.contains_key(&self.confirmed_frame)
            && self.confirmed_frame < current_f
        {
            self.confirmed_frame += 1;
        }

        // 4. Snapshot current state before advancing live frame
        let f = self.sim.frame;
        let slot = (f as usize) % SNAPSHOT_RING;
        self.snapshots[slot] = Some((f, self.sim.clone()));

        // 5. Step live frame forward and return fresh events for audio/FX!
        let (p1_b, p2_b) = self.inputs_for_frame(f);
        self.last_p1_bits = p1_b;
        self.last_p2_bits = p2_b;
        let events = self.sim.step(p1_b, p2_b);
        if f % 30 == 0 && self.remote_inputs.contains_key(&f) {
            self.local_checksums.insert(f, self.sim.checksum());
        }

        // Prune old history (> 64 frames behind)
        if f > 64 {
            let old = f - 64;
            self.local_inputs.remove(&old);
            self.remote_inputs.remove(&old);
            self.predicted_remote.remove(&old);
            self.local_checksums.remove(&old);
        }

        events
    }

    fn dump_desync_log(&self, frame: u32, local_v: u32, remote_v: u32) {
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let dir = base.join("debug_logs");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("desync_frame_{frame}.txt"));
        let mut out = format!(
            "DESYNC DETECTED at frame {frame}\nrole={} local={:?} remote={:?}\nlocal_checksum=0x{local_v:08X} remote_checksum=0x{remote_v:08X}\n\nRecent 30 frames (frame: local_bits remote_bits):\n",
            if self.is_host { "HOST" } else { "CLIENT" },
            self.local_id,
            self.remote_id
        );
        let start = frame.saturating_sub(29);
        for f in start..=frame {
            let lb = self.local_inputs.get(&f).copied().unwrap_or(0);
            let rb = self.remote_inputs.get(&f).copied().unwrap_or(0);
            out.push_str(&format!("  f={f:05}: local=0x{lb:04X} remote=0x{rb:04X}\n"));
        }
        let _ = std::fs::write(path, out);
    }

    fn inputs_for_frame(&mut self, f: u32) -> (u16, u16) {
        let local_b = self.local_inputs.get(&f).copied().unwrap_or(0);
        let remote_b = if let Some(&confirmed) = self.remote_inputs.get(&f) {
            self.predicted_remote.remove(&f);
            confirmed
        } else {
            // Predict using hold-only bits of last confirmed remote input
            let pred = FighterInput::hold_only_bits(self.last_remote_bits);
            self.predicted_remote.insert(f, pred);
            pred
        };
        if self.is_host {
            (local_b, remote_b)
        } else {
            (remote_b, local_b)
        }
    }
}
