#![no_std]

//! Host-testable primitives for the APP/Pulsar controller client role.
//!
//! This models the public Patchvara research profile tested with a left Quest 2
//! controller on firmware v1.9.2. It is not Touch Pro / Starlet compatibility
//! code and contains no RADIO peripheral driver.

use aes::Aes128;
use ccm::{
    aead::{AeadInPlace, KeyInit},
    consts::{U13, U4},
    Ccm,
};

pub const APP_S0_BEACON: u8 = 0x04;
pub const LINK_ADDRESS_LEN: usize = 4;
pub const LINK_KEY_LEN: usize = 16;
pub const DEVICE_ID_LEN: usize = 8;

pub const SLOT_PERIOD_US: u64 = 2_000;
pub const RADIO_ADDRESS_TO_PREAMBLE_US: u64 = 24;
pub const RX_GUARD_BEFORE_US: u64 = 100;
pub const RX_WINDOW_WIDTH_US: u64 = 400;
pub const SEEK_DWELL_US: u64 = 75_000;
pub const MAX_MISSED_BEACONS: u8 = 24;

pub const SEEK_CHANNELS: [u8; 3] = [0, 17, 36];
pub const ANSWER_OFFSETS_US: [u64; 5] = [350, 575, 875, 1_175, 1_475];

const CHANNEL_COUNT: u8 = 37;
const CHANNEL_MASK_BITS: u64 = (1u64 << 40) - 1;
const CHANNEL_MASK_RESERVED_BITS: u64 = 0b111;
const HOST_TIME_MASK: u64 = (1u64 << 48) - 1;
const HOST_TIME_HALF_RANGE: u64 = 1u64 << 47;
const TIMER32_HALF_RANGE: u32 = 1u32 << 31;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeaconError {
    WrongS0,
    BodyTooShort,
    BodyTooLong,
    RawHopOutOfRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beacon<'a> {
    pub channel_mask_raw: u64,
    pub raw_hop_index: u8,
    pub sync_interval_slots: u16,
    pub system_time_us: u64,
    pub payload: &'a [u8],
}

impl<'a> Beacon<'a> {
    /// Parse S0 and the LEN-byte packet body supplied by the radio driver.
    pub fn parse(s0: u8, body: &'a [u8]) -> Result<Self, BeaconError> {
        if s0 != APP_S0_BEACON {
            return Err(BeaconError::WrongS0);
        }
        if body.len() < 26 {
            return Err(BeaconError::BodyTooShort);
        }
        if body.len() > 70 {
            return Err(BeaconError::BodyTooLong);
        }

        let mut mask = 0u64;
        for (index, byte) in body[0..5].iter().enumerate() {
            mask |= (*byte as u64) << (index * 8);
        }
        let raw_hop_index = body[5];
        if raw_hop_index >= CHANNEL_COUNT {
            return Err(BeaconError::RawHopOutOfRange);
        }

        let sync_interval_slots = u16::from_le_bytes([body[6], body[7]]);
        let mut system_time_us = 0u64;
        for index in 0..6 {
            system_time_us |= (body[8 + index] as u64) << (index * 8);
        }

        Ok(Self {
            channel_mask_raw: mask,
            raw_hop_index,
            sync_interval_slots,
            system_time_us,
            payload: &body[14..],
        })
    }

    pub fn channel_map(&self) -> Result<ChannelMap, ChannelMapError> {
        ChannelMap::from_raw_mask(self.channel_mask_raw)
    }

    pub fn accept_for(&self, device_id: &[u8; DEVICE_ID_LEN]) -> Option<u8> {
        let payload = self.payload;
        if payload.len() != 12 || payload[0..3] != [0x01, 0x00, 0x02] {
            return None;
        }
        if payload[3..11] != device_id[..] {
            return None;
        }
        let endpoint = payload[11];
        if (1..=4).contains(&endpoint) {
            Some(endpoint)
        } else {
            None
        }
    }

    pub fn is_idle(&self) -> bool {
        self.payload.len() == 12 && self.payload.iter().all(|byte| *byte == 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelMapError {
    ReservedBitsSet,
    FewerThanEightChannels,
    HostHasNoSeekChannel,
    RawChannelOutOfRange,
}

/// Channel c is represented by bit c+3 in the 40-bit wire mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelMap {
    raw_mask: u64,
    good_channels: [u8; 37],
    len: u8,
}

impl ChannelMap {
    pub fn from_raw_mask(raw_mask: u64) -> Result<Self, ChannelMapError> {
        if raw_mask & !CHANNEL_MASK_BITS != 0 || raw_mask & CHANNEL_MASK_RESERVED_BITS != 0 {
            return Err(ChannelMapError::ReservedBitsSet);
        }

        let mut good_channels = [0u8; 37];
        let mut len = 0usize;
        for channel in 0..CHANNEL_COUNT {
            if raw_mask & (1u64 << (channel + 3)) != 0 {
                good_channels[len] = channel;
                len += 1;
            }
        }
        if len < 8 {
            return Err(ChannelMapError::FewerThanEightChannels);
        }
        Ok(Self {
            raw_mask,
            good_channels,
            len: len as u8,
        })
    }

    pub fn from_wire_bytes(bytes: [u8; 5]) -> Result<Self, ChannelMapError> {
        let mut mask = 0u64;
        for (index, byte) in bytes.iter().enumerate() {
            mask |= (*byte as u64) << (index * 8);
        }
        Self::from_raw_mask(mask)
    }

    pub const fn raw_mask(&self) -> u64 {
        self.raw_mask
    }

    pub const fn len(&self) -> u8 {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn contains(&self, channel: u8) -> bool {
        channel < CHANNEL_COUNT && (self.raw_mask & (1u64 << (channel + 3))) != 0
    }

    pub fn contains_seek_channel(&self) -> bool {
        SEEK_CHANNELS.iter().any(|channel| self.contains(*channel))
    }

    pub fn validate_for_host(&self) -> Result<(), ChannelMapError> {
        if self.contains_seek_channel() {
            Ok(())
        } else {
            Err(ChannelMapError::HostHasNoSeekChannel)
        }
    }

    /// Apply G[raw % |G|] only when raw is not itself enabled.
    pub fn map_raw(&self, raw: u8) -> Result<u8, ChannelMapError> {
        if raw >= CHANNEL_COUNT {
            return Err(ChannelMapError::RawChannelOutOfRange);
        }
        if self.contains(raw) {
            return Ok(raw);
        }
        Ok(self.good_channels[(raw as usize) % self.len as usize])
    }

    pub fn frequency_mhz(channel: u8) -> Result<u16, ChannelMapError> {
        if channel >= CHANNEL_COUNT {
            return Err(ChannelMapError::RawChannelOutOfRange);
        }
        let base = if channel <= 10 { 2_404 } else { 2_406 };
        Ok(base + 2 * channel as u16)
    }
}

pub fn hop_seed(link_address: &[u8; LINK_ADDRESS_LEN]) -> u8 {
    (link_address[0] % 11) + 5
}

pub fn advance_raw_hop(raw: u8, seed: u8, delta_slots: u32) -> Option<u8> {
    if raw >= CHANNEL_COUNT || !(5..=15).contains(&seed) {
        return None;
    }
    Some(((raw as u64 + seed as u64 * delta_slots as u64) % CHANNEL_COUNT as u64) as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerExtendEvent {
    FirstSample,
    Forward,
    Wrapped,
    OutOfOrder,
    LatePreviousEpoch,
}

/// Extend the 32-bit MCU microsecond timer, tolerating small backwards lookups.
pub struct Timer32Extender {
    initialized: bool,
    last_raw: u32,
    epoch: u64,
    last_extended: u64,
}

impl Timer32Extender {
    pub const fn new() -> Self {
        Self {
            initialized: false,
            last_raw: 0,
            epoch: 0,
            last_extended: 0,
        }
    }

    pub fn extend(&mut self, raw: u32) -> (u64, TimerExtendEvent) {
        if !self.initialized {
            self.initialized = true;
            self.last_raw = raw;
            self.last_extended = raw as u64;
            return (self.last_extended, TimerExtendEvent::FirstSample);
        }

        if raw < self.last_raw {
            let backwards = self.last_raw - raw;
            if backwards > TIMER32_HALF_RANGE {
                self.epoch = self.epoch.wrapping_add(1);
                self.last_raw = raw;
                self.last_extended = (self.epoch << 32) | raw as u64;
                (self.last_extended, TimerExtendEvent::Wrapped)
            } else {
                (
                    (self.epoch << 32) | raw as u64,
                    TimerExtendEvent::OutOfOrder,
                )
            }
        } else {
            let forwards = raw - self.last_raw;
            if forwards > TIMER32_HALF_RANGE {
                let previous_epoch = self.epoch.saturating_sub(1);
                (
                    (previous_epoch << 32) | raw as u64,
                    TimerExtendEvent::LatePreviousEpoch,
                )
            } else {
                self.last_raw = raw;
                self.last_extended = (self.epoch << 32) | raw as u64;
                (self.last_extended, TimerExtendEvent::Forward)
            }
        }
    }

    pub const fn last_extended(&self) -> Option<u64> {
        if self.initialized {
            Some(self.last_extended)
        } else {
            None
        }
    }
}

impl Default for Timer32Extender {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockReject {
    AddressTimestampUnderflow,
    LocalTimeNotIncreasing,
    HostTimeNotIncreasing,
    DriftExceeded,
    OffsetOutOfRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockUpdate {
    Initialized { offset_us: i64 },
    Accepted { offset_us: i64 },
    Rejected(ClockReject),
}

/// Map extended local TIMER time into the host's 48-bit beacon clock.
pub struct HostClockDiscipline {
    initialized: bool,
    last_local_on_air_us: u64,
    last_host_raw48: u64,
    last_host_extended_us: u64,
    offset_us: i64,
    rejected_samples: u32,
}

impl HostClockDiscipline {
    pub const fn new() -> Self {
        Self {
            initialized: false,
            last_local_on_air_us: 0,
            last_host_raw48: 0,
            last_host_extended_us: 0,
            offset_us: 0,
            rejected_samples: 0,
        }
    }

    /// Re-anchor from RADIO ADDRESS event: preamble start is 24 us earlier.
    pub fn observe_radio_address(
        &mut self,
        radio_address_event_local_us: u64,
        host_system_time48_us: u64,
    ) -> ClockUpdate {
        if host_system_time48_us > HOST_TIME_MASK {
            return self.reject(ClockReject::HostTimeNotIncreasing);
        }
        let Some(local_on_air_us) =
            radio_address_event_local_us.checked_sub(RADIO_ADDRESS_TO_PREAMBLE_US)
        else {
            return self.reject(ClockReject::AddressTimestampUnderflow);
        };

        if !self.initialized {
            let offset = host_system_time48_us as i128 - local_on_air_us as i128;
            let Ok(offset_us) = i64::try_from(offset) else {
                return self.reject(ClockReject::OffsetOutOfRange);
            };
            self.initialized = true;
            self.last_local_on_air_us = local_on_air_us;
            self.last_host_raw48 = host_system_time48_us;
            self.last_host_extended_us = host_system_time48_us;
            self.offset_us = offset_us;
            return ClockUpdate::Initialized { offset_us };
        }

        if local_on_air_us <= self.last_local_on_air_us {
            return self.reject(ClockReject::LocalTimeNotIncreasing);
        }

        let host_delta = host_system_time48_us.wrapping_sub(self.last_host_raw48) & HOST_TIME_MASK;
        if host_delta == 0 || host_delta >= HOST_TIME_HALF_RANGE {
            return self.reject(ClockReject::HostTimeNotIncreasing);
        }

        let local_delta = local_on_air_us - self.last_local_on_air_us;
        let drift = local_delta.abs_diff(host_delta);
        let allowed_drift = 50u64.saturating_add(local_delta.saturating_mul(50) / 1_000_000);
        if drift > allowed_drift {
            return self.reject(ClockReject::DriftExceeded);
        }

        let Some(host_extended) = self.last_host_extended_us.checked_add(host_delta) else {
            return self.reject(ClockReject::OffsetOutOfRange);
        };
        let offset = host_extended as i128 - local_on_air_us as i128;
        let Ok(offset_us) = i64::try_from(offset) else {
            return self.reject(ClockReject::OffsetOutOfRange);
        };

        self.last_local_on_air_us = local_on_air_us;
        self.last_host_raw48 = host_system_time48_us;
        self.last_host_extended_us = host_extended;
        self.offset_us = offset_us;
        ClockUpdate::Accepted { offset_us }
    }

    fn reject(&mut self, reason: ClockReject) -> ClockUpdate {
        self.rejected_samples = self.rejected_samples.wrapping_add(1);
        ClockUpdate::Rejected(reason)
    }

    pub const fn offset_us(&self) -> Option<i64> {
        if self.initialized {
            Some(self.offset_us)
        } else {
            None
        }
    }

    pub const fn rejected_samples(&self) -> u32 {
        self.rejected_samples
    }

    /// Translate local MCU timer time using the most recently accepted beacon.
    ///
    /// This does not enforce anchor freshness; use `to_host_time_fresh` for
    /// packet/report generation so a stale clock offset cannot be used forever.
    pub fn to_host_time(&self, local_time_us: u64) -> Option<u64> {
        if !self.initialized {
            return None;
        }
        u64::try_from(local_time_us as i128 + self.offset_us as i128).ok()
    }

    /// Translate only while the last accepted beacon anchor is still fresh.
    ///
    /// The requested local timestamp must be at or after the anchor and no
    /// more than `max_age_us` after it. This is intentionally caller-configured:
    /// allowed age depends on the report cadence and oscillator error budget.
    pub fn to_host_time_fresh(&self, local_time_us: u64, max_age_us: u64) -> Option<u64> {
        if !self.initialized {
            return None;
        }
        let age_us = local_time_us.checked_sub(self.last_local_on_air_us)?;
        if age_us > max_age_us {
            return None;
        }
        self.to_host_time(local_time_us)
    }

    pub const fn last_host_extended_us(&self) -> Option<u64> {
        if self.initialized {
            Some(self.last_host_extended_us)
        } else {
            None
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

impl Default for HostClockDiscipline {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReceiveWindow {
    pub expected_on_air_us: u64,
    pub opens_at_us: u64,
    pub closes_at_us: u64,
}

impl ReceiveWindow {
    pub fn around(expected_on_air_us: u64) -> Self {
        Self {
            expected_on_air_us,
            opens_at_us: expected_on_air_us.saturating_sub(RX_GUARD_BEFORE_US),
            closes_at_us: expected_on_air_us + (RX_WINDOW_WIDTH_US - RX_GUARD_BEFORE_US),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioTiming {
    /// Board-measured delay from PPI timer compare to first preamble bit.
    pub txen_to_on_air_us: u32,
    pub programming_guard_us: u32,
}

impl RadioTiming {
    /// Research baseline only; measure this on the selected board.
    pub const RESEARCH_BASELINE: Self = Self {
        txen_to_on_air_us: 40,
        programming_guard_us: 20,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduleError {
    NoBeaconAnchor,
    TargetUnderflow,
    TimerCompareUnderflow,
    TooLate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TxSchedule {
    pub on_air_deadline_us: u64,
    pub timer_compare_us: u64,
    pub latest_safe_arm_us: u64,
    pub lead_to_timer_compare_us: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attachment {
    Unattached,
    Assigned { endpoint: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientPhase {
    Seeking,
    Tracking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerKind {
    AttachRequest,
    EndpointAnswer { endpoint: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnswerPlan {
    pub prefix: u8,
    pub offset_us: u64,
    pub kind: AnswerKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttachRequest {
    pub bytes: [u8; 14],
}

impl AttachRequest {
    pub fn new(device_id: [u8; DEVICE_ID_LEN], controller_type: [u8; 4]) -> Self {
        let mut bytes = [0u8; 14];
        bytes[0] = 0x00;
        bytes[1] = 0x01;
        bytes[2..10].copy_from_slice(&device_id);
        bytes[10..14].copy_from_slice(&controller_type);
        Self { bytes }
    }

    /// Hand identifier is byte 2 of controller_type, packet byte 12.
    pub const fn hand(&self) -> u8 {
        self.bytes[12]
    }
}

/// High-level answer classification supported by the published APP-link
/// article. Notification record contents remain opaque until their separate
/// data-format research is incorporated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecryptedAnswer<'a> {
    AttachRequest {
        device_id: [u8; DEVICE_ID_LEN],
        controller_type: [u8; 4],
    },
    Notifications {
        endpoint: u8,
        header: [u8; 7],
        records: &'a [u8],
    },
    CommandReply {
        endpoint: u8,
        command: u8,
        tl_status: u8,
        data: &'a [u8],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerParseError {
    UnknownPrefix,
    TooShort,
    InvalidAttachHeader,
    EndpointMismatch { expected: u8, observed: u8 },
}

/// Classify one already-authenticated/decrypted answer using its radio prefix.
///
/// Prefix 0x01 carries a 14-byte attach request. Prefixes 0x02–0x05 identify
/// endpoints 1–4. The published APP-link article defines a notification as a
/// seven-byte header followed by records, selected by bit 6 of header byte 2;
/// those fields and records are returned without interpretation.
pub fn parse_decrypted_answer(
    prefix: u8,
    plaintext: &[u8],
) -> Result<DecryptedAnswer<'_>, AnswerParseError> {
    match prefix {
        0x01 => {
            if plaintext.len() != 14 {
                return Err(AnswerParseError::TooShort);
            }
            if plaintext[0..2] != [0x00, 0x01] {
                return Err(AnswerParseError::InvalidAttachHeader);
            }
            let mut device_id = [0u8; DEVICE_ID_LEN];
            device_id.copy_from_slice(&plaintext[2..10]);
            let mut controller_type = [0u8; 4];
            controller_type.copy_from_slice(&plaintext[10..14]);
            Ok(DecryptedAnswer::AttachRequest {
                device_id,
                controller_type,
            })
        }
        0x02..=0x05 => {
            if plaintext.len() < 3 {
                return Err(AnswerParseError::TooShort);
            }
            let expected_endpoint = prefix - 1;
            let endpoint = plaintext[0];
            if endpoint != expected_endpoint {
                return Err(AnswerParseError::EndpointMismatch {
                    expected: expected_endpoint,
                    observed: endpoint,
                });
            }

            let flags = plaintext[2];
            if flags & 0x40 != 0 {
                if plaintext.len() < 7 {
                    return Err(AnswerParseError::TooShort);
                }
                let mut header = [0u8; 7];
                header.copy_from_slice(&plaintext[..7]);
                Ok(DecryptedAnswer::Notifications {
                    endpoint,
                    header,
                    records: &plaintext[7..],
                })
            } else {
                Ok(DecryptedAnswer::CommandReply {
                    endpoint,
                    command: plaintext[1],
                    tl_status: flags,
                    data: &plaintext[3..],
                })
            }
        }
        _ => Err(AnswerParseError::UnknownPrefix),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientError {
    Beacon(BeaconError),
    InvalidInitialChannelMap(ChannelMapError),
    InvalidObservedChannel,
    ObservedChannelMismatch { expected: u8, observed: u8 },
    AddressTimestampUnderflow,
    NoTrackingAnchor,
    MissCounterOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeaconReceipt {
    pub channel_for_received_beacon: u8,
    pub channel_for_next_slot: u8,
    pub raw_hop_index: u8,
    pub mask_changed: bool,
    pub mask_accepted: bool,
    pub attached_now: Option<u8>,
    pub clock_update: ClockUpdate,
    pub answer: AnswerPlan,
    pub beacon_on_air_local_us: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissResult {
    StillTracking { missed_total: u8, next_channel: u8 },
    LinkLost,
}

/// Deterministic client-side state machine. It owns no hardware or radio IRQs.
pub struct AppClient {
    link_address: [u8; LINK_ADDRESS_LEN],
    device_id: [u8; DEVICE_ID_LEN],
    controller_type: [u8; 4],
    phase: ClientPhase,
    attachment: Attachment,
    channel_map: Option<ChannelMap>,
    raw_hop_index: Option<u8>,
    last_beacon_on_air_local_us: Option<u64>,
    next_beacon_on_air_local_us: Option<u64>,
    seek_epoch_local_us: u64,
    missed_since_beacon: u8,
    clock: HostClockDiscipline,
}

impl AppClient {
    pub const fn new(
        link_address: [u8; LINK_ADDRESS_LEN],
        device_id: [u8; DEVICE_ID_LEN],
        controller_type: [u8; 4],
        seek_epoch_local_us: u64,
    ) -> Self {
        Self {
            link_address,
            device_id,
            controller_type,
            phase: ClientPhase::Seeking,
            attachment: Attachment::Unattached,
            channel_map: None,
            raw_hop_index: None,
            last_beacon_on_air_local_us: None,
            next_beacon_on_air_local_us: None,
            seek_epoch_local_us,
            missed_since_beacon: 0,
            clock: HostClockDiscipline::new(),
        }
    }

    pub const fn phase(&self) -> ClientPhase {
        self.phase
    }

    pub const fn attachment(&self) -> Attachment {
        self.attachment
    }

    pub const fn missed_since_beacon(&self) -> u8 {
        self.missed_since_beacon
    }

    pub const fn channel_map(&self) -> Option<ChannelMap> {
        self.channel_map
    }

    pub const fn raw_hop_index(&self) -> Option<u8> {
        self.raw_hop_index
    }

    pub const fn clock(&self) -> &HostClockDiscipline {
        &self.clock
    }

    /// Convert a local timer timestamp only while the latest beacon anchor is fresh.
    pub fn host_time_for_local(&self, local_time_us: u64, max_anchor_age_us: u64) -> Option<u64> {
        self.clock
            .to_host_time_fresh(local_time_us, max_anchor_age_us)
    }

    pub fn seek_channel_at(&self, local_now_us: u64) -> u8 {
        let elapsed = local_now_us.saturating_sub(self.seek_epoch_local_us);
        let index = ((elapsed / SEEK_DWELL_US) % SEEK_CHANNELS.len() as u64) as usize;
        SEEK_CHANNELS[index]
    }

    pub fn next_listen_channel(&self, local_now_us: u64) -> Option<u8> {
        match self.phase {
            ClientPhase::Seeking => Some(self.seek_channel_at(local_now_us)),
            ClientPhase::Tracking => {
                let raw = self.raw_hop_index?;
                let next_raw = advance_raw_hop(raw, hop_seed(&self.link_address), 1)?;
                self.channel_map?.map_raw(next_raw).ok()
            }
        }
    }

    pub fn next_receive_window(&self) -> Option<ReceiveWindow> {
        self.next_beacon_on_air_local_us.map(ReceiveWindow::around)
    }

    pub fn on_beacon(
        &mut self,
        s0: u8,
        body: &[u8],
        radio_address_event_local_us: u64,
        observed_rx_channel: u8,
    ) -> Result<BeaconReceipt, ClientError> {
        if observed_rx_channel >= CHANNEL_COUNT {
            return Err(ClientError::InvalidObservedChannel);
        }
        let beacon = Beacon::parse(s0, body).map_err(ClientError::Beacon)?;
        let beacon_on_air_local_us = radio_address_event_local_us
            .checked_sub(RADIO_ADDRESS_TO_PREAMBLE_US)
            .ok_or(ClientError::AddressTimestampUnderflow)?;

        let old_map = self.channel_map;
        let channel_for_received_beacon = match old_map {
            Some(map) => {
                let expected = map
                    .map_raw(beacon.raw_hop_index)
                    .map_err(ClientError::InvalidInitialChannelMap)?;
                if observed_rx_channel != expected {
                    return Err(ClientError::ObservedChannelMismatch {
                        expected,
                        observed: observed_rx_channel,
                    });
                }
                expected
            }
            None => observed_rx_channel,
        };

        let (next_map, mask_accepted) = match beacon.channel_map() {
            Ok(map) => (Some(map), true),
            Err(error) => match old_map {
                Some(map) => (Some(map), false),
                None => return Err(ClientError::InvalidInitialChannelMap(error)),
            },
        };
        let next_map = next_map.ok_or(ClientError::InvalidInitialChannelMap(
            ChannelMapError::FewerThanEightChannels,
        ))?;

        let mask_changed = old_map.map(|map| map.raw_mask()) != Some(next_map.raw_mask());
        let clock_update = self
            .clock
            .observe_radio_address(radio_address_event_local_us, beacon.system_time_us);

        // Accept is meaningful only while seeking an endpoint. Ignore
        // duplicates once attached; do not let a repeated host control payload
        // silently move an already-joined client to another endpoint.
        let attached_now = match self.attachment {
            Attachment::Unattached => beacon.accept_for(&self.device_id),
            Attachment::Assigned { .. } => None,
        };
        if let Some(endpoint) = attached_now {
            self.attachment = Attachment::Assigned { endpoint };
        }

        self.channel_map = Some(next_map);
        self.raw_hop_index = Some(beacon.raw_hop_index);
        self.phase = ClientPhase::Tracking;
        self.last_beacon_on_air_local_us = Some(beacon_on_air_local_us);
        self.next_beacon_on_air_local_us =
            Some(beacon_on_air_local_us.saturating_add(SLOT_PERIOD_US));
        self.missed_since_beacon = 0;

        let next_raw = advance_raw_hop(beacon.raw_hop_index, hop_seed(&self.link_address), 1)
            .ok_or(ClientError::InvalidObservedChannel)?;
        let channel_for_next_slot = next_map
            .map_raw(next_raw)
            .map_err(|_| ClientError::InvalidObservedChannel)?;

        Ok(BeaconReceipt {
            channel_for_received_beacon,
            channel_for_next_slot,
            raw_hop_index: beacon.raw_hop_index,
            mask_changed,
            mask_accepted,
            attached_now,
            clock_update,
            answer: self.answer_plan(),
            beacon_on_air_local_us,
        })
    }

    pub fn answer_plan(&self) -> AnswerPlan {
        match self.attachment {
            Attachment::Unattached => AnswerPlan {
                prefix: 0x01,
                offset_us: ANSWER_OFFSETS_US[0],
                kind: AnswerKind::AttachRequest,
            },
            Attachment::Assigned { endpoint } => AnswerPlan {
                prefix: endpoint + 1,
                offset_us: ANSWER_OFFSETS_US[endpoint as usize],
                kind: AnswerKind::EndpointAnswer { endpoint },
            },
        }
    }

    pub fn attach_request(&self) -> AttachRequest {
        AttachRequest::new(self.device_id, self.controller_type)
    }

    pub fn schedule_answer(
        &self,
        local_now_us: u64,
        timing: RadioTiming,
    ) -> Result<TxSchedule, ScheduleError> {
        let beacon_start = self
            .last_beacon_on_air_local_us
            .ok_or(ScheduleError::NoBeaconAnchor)?;
        let answer = self.answer_plan();
        let on_air_deadline_us = beacon_start
            .checked_add(answer.offset_us)
            .ok_or(ScheduleError::TargetUnderflow)?;
        let timer_compare_us = on_air_deadline_us
            .checked_sub(timing.txen_to_on_air_us as u64)
            .ok_or(ScheduleError::TimerCompareUnderflow)?;
        let latest_safe_arm_us = timer_compare_us
            .checked_sub(timing.programming_guard_us as u64)
            .ok_or(ScheduleError::TimerCompareUnderflow)?;
        if local_now_us > latest_safe_arm_us {
            return Err(ScheduleError::TooLate);
        }
        Ok(TxSchedule {
            on_air_deadline_us,
            timer_compare_us,
            latest_safe_arm_us,
            lead_to_timer_compare_us: timer_compare_us - local_now_us,
        })
    }

    pub fn on_missed_beacons(&mut self, count: u8) -> Result<MissResult, ClientError> {
        if count == 0 {
            let next_channel = self.next_listen_channel(0).unwrap_or(0);
            return Ok(MissResult::StillTracking {
                missed_total: self.missed_since_beacon,
                next_channel,
            });
        }
        if self.phase != ClientPhase::Tracking {
            return Ok(MissResult::LinkLost);
        }

        let missed_total = self
            .missed_since_beacon
            .checked_add(count)
            .ok_or(ClientError::MissCounterOverflow)?;
        let raw = self.raw_hop_index.ok_or(ClientError::NoTrackingAnchor)?;
        let new_raw = advance_raw_hop(raw, hop_seed(&self.link_address), count as u32)
            .ok_or(ClientError::NoTrackingAnchor)?;
        self.raw_hop_index = Some(new_raw);

        if let Some(expected) = self.next_beacon_on_air_local_us {
            self.next_beacon_on_air_local_us =
                Some(expected.saturating_add(SLOT_PERIOD_US.saturating_mul(count as u64)));
        }
        self.missed_since_beacon = missed_total;

        if missed_total > MAX_MISSED_BEACONS {
            self.reset_to_seeking();
            return Ok(MissResult::LinkLost);
        }

        let next_raw = advance_raw_hop(new_raw, hop_seed(&self.link_address), 1)
            .ok_or(ClientError::NoTrackingAnchor)?;
        let next_channel = self
            .channel_map
            .ok_or(ClientError::NoTrackingAnchor)?
            .map_raw(next_raw)
            .map_err(|_| ClientError::NoTrackingAnchor)?;
        Ok(MissResult::StillTracking {
            missed_total,
            next_channel,
        })
    }

    pub fn reset_to_seeking(&mut self) {
        self.phase = ClientPhase::Seeking;
        self.attachment = Attachment::Unattached;
        self.channel_map = None;
        self.raw_hop_index = None;
        self.last_beacon_on_air_local_us = None;
        self.next_beacon_on_air_local_us = None;
        self.missed_since_beacon = 0;
        self.clock.reset();
    }
}

/// Five zero bytes + LE48(beacon_time + slot_delta*2000) + LE16(sync interval).
pub fn app_nonce(
    beacon_system_time_us: u64,
    slots_advanced: u32,
    sync_interval_slots: u16,
) -> [u8; 13] {
    let mut nonce = [0u8; 13];
    let time = beacon_system_time_us
        .wrapping_add((slots_advanced as u64).wrapping_mul(SLOT_PERIOD_US))
        & HOST_TIME_MASK;
    nonce[5..11].copy_from_slice(&time.to_le_bytes()[..6]);
    nonce[11..13].copy_from_slice(&sync_interval_slots.to_le_bytes());
    nonce
}

pub const fn app_aad(s0: u8) -> [u8; 1] {
    [s0 & 0xE3]
}

type AppCcm = Ccm<Aes128, U4, U13>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CcmError {
    InvalidKey,
    AuthenticationFailed,
}

pub fn encrypt_answer(
    key: &[u8; LINK_KEY_LEN],
    nonce: &[u8; 13],
    s0: u8,
    plaintext_in_out: &mut [u8],
) -> Result<[u8; 4], CcmError> {
    let cipher = AppCcm::new_from_slice(key).map_err(|_| CcmError::InvalidKey)?;
    let tag = cipher
        .encrypt_in_place_detached(
            ccm::aead::generic_array::GenericArray::from_slice(nonce),
            &app_aad(s0),
            plaintext_in_out,
        )
        .map_err(|_| CcmError::AuthenticationFailed)?;
    let mut mic = [0u8; 4];
    mic.copy_from_slice(tag.as_slice());
    Ok(mic)
}

pub fn decrypt_answer(
    key: &[u8; LINK_KEY_LEN],
    nonce: &[u8; 13],
    s0: u8,
    ciphertext_in_out: &mut [u8],
    mic: &[u8; 4],
) -> Result<(), CcmError> {
    let cipher = AppCcm::new_from_slice(key).map_err(|_| CcmError::InvalidKey)?;
    cipher
        .decrypt_in_place_detached(
            ccm::aead::generic_array::GenericArray::from_slice(nonce),
            &app_aad(s0),
            ciphertext_in_out,
            ccm::aead::generic_array::GenericArray::from_slice(mic),
        )
        .map_err(|_| CcmError::AuthenticationFailed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_channels_map() -> ChannelMap {
        ChannelMap::from_raw_mask(CHANNEL_MASK_BITS & !CHANNEL_MASK_RESERVED_BITS).unwrap()
    }

    fn make_beacon_body(
        mask: u64,
        raw_hop: u8,
        sync_interval: u16,
        host_time: u64,
        payload: &[u8; 12],
    ) -> [u8; 26] {
        let mut body = [0u8; 26];
        for (index, byte) in body[..5].iter_mut().enumerate() {
            *byte = (mask >> (index * 8)) as u8;
        }
        body[5] = raw_hop;
        body[6..8].copy_from_slice(&sync_interval.to_le_bytes());
        body[8..14].copy_from_slice(&host_time.to_le_bytes()[..6]);
        body[14..].copy_from_slice(payload);
        body
    }

    #[test]
    fn channel_mask_mapping_matches_published_six_slot_vector() {
        let seed = hop_seed(&[0x3D, 0, 0, 0]);
        assert_eq!(seed, 11);
        let excluded = ((1u64 << 10) - 1) << (10 + 3);
        let map = ChannelMap::from_raw_mask(
            (CHANNEL_MASK_BITS & !CHANNEL_MASK_RESERVED_BITS) & !excluded,
        )
        .unwrap();
        let mut raw = 11u8;
        let expected_raw = [11, 22, 33, 7, 18, 29];
        let expected_masked = [21, 22, 33, 7, 28, 29];
        for index in 0..expected_raw.len() {
            assert_eq!(raw, expected_raw[index]);
            assert_eq!(map.map_raw(raw).unwrap(), expected_masked[index]);
            raw = advance_raw_hop(raw, seed, 1).unwrap();
        }
    }

    #[test]
    fn frequency_mapping_skips_pairing_channel() {
        assert_eq!(ChannelMap::frequency_mhz(10), Ok(2_424));
        assert_eq!(ChannelMap::frequency_mhz(11), Ok(2_428));
        assert_eq!(ChannelMap::frequency_mhz(36), Ok(2_478));
    }

    #[test]
    fn mask_validation_distinguishes_client_rules_and_host_seek_rule() {
        let no_seek = ChannelMap::from_raw_mask(
            (((1u64 << 37) - 1) << 3) & !((1u64 << (17 + 3)) | (1u64 << (36 + 3)) | (1u64 << 3)),
        )
        .unwrap();
        assert_eq!(
            no_seek.validate_for_host(),
            Err(ChannelMapError::HostHasNoSeekChannel)
        );
        assert_eq!(
            ChannelMap::from_raw_mask(0b001),
            Err(ChannelMapError::ReservedBitsSet)
        );
        assert_eq!(
            ChannelMap::from_raw_mask(0b1111u64 << 3),
            Err(ChannelMapError::FewerThanEightChannels)
        );
        assert!(all_channels_map().validate_for_host().is_ok());
    }

    #[test]
    fn parses_beacon_and_accept_payload() {
        let map = all_channels_map();
        let device_id = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut accept = [0u8; 12];
        accept[..3].copy_from_slice(&[1, 0, 2]);
        accept[3..11].copy_from_slice(&device_id);
        accept[11] = 3;
        let body = make_beacon_body(map.raw_mask(), 17, 9, 0x0102_0304_0506, &accept);
        let beacon = Beacon::parse(APP_S0_BEACON, &body).unwrap();
        assert_eq!(beacon.raw_hop_index, 17);
        assert_eq!(beacon.sync_interval_slots, 9);
        assert_eq!(beacon.system_time_us, 0x0102_0304_0506);
        assert_eq!(beacon.accept_for(&device_id), Some(3));
        assert_eq!(beacon.accept_for(&[0; 8]), None);
    }

    #[test]
    fn beacon_rejects_short_payload_wrong_s0_and_bad_raw_index() {
        let mut body = [0u8; 26];
        body[5] = 37;
        assert_eq!(Beacon::parse(0, &body), Err(BeaconError::WrongS0));
        assert_eq!(
            Beacon::parse(APP_S0_BEACON, &body),
            Err(BeaconError::RawHopOutOfRange)
        );
        assert_eq!(
            Beacon::parse(APP_S0_BEACON, &body[..25]),
            Err(BeaconError::BodyTooShort)
        );
    }

    #[test]
    fn classifies_attach_request_answer() {
        let mut plaintext = [0u8; 14];
        plaintext[..2].copy_from_slice(&[0x00, 0x01]);
        plaintext[2..10].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        plaintext[10..14].copy_from_slice(&[0x01, 0x11, 0x01, 0x13]);
        assert_eq!(
            parse_decrypted_answer(0x01, &plaintext).unwrap(),
            DecryptedAnswer::AttachRequest {
                device_id: [1, 2, 3, 4, 5, 6, 7, 8],
                controller_type: [0x01, 0x11, 0x01, 0x13],
            }
        );
    }

    #[test]
    fn classifies_notification_and_preserves_opaque_records() {
        let plaintext = [1, 0x01, 0x40, 0xAA, 0xBB, 0xCC, 0xDD, 0x05, 0x01];
        assert_eq!(
            parse_decrypted_answer(0x02, &plaintext).unwrap(),
            DecryptedAnswer::Notifications {
                endpoint: 1,
                header: [1, 0x01, 0x40, 0xAA, 0xBB, 0xCC, 0xDD],
                records: &[0x05, 0x01],
            }
        );
    }

    #[test]
    fn classifies_command_reply_without_interpreting_status() {
        let plaintext = [2, 0x24, 0x03, 0x12, 0x34];
        assert_eq!(
            parse_decrypted_answer(0x03, &plaintext).unwrap(),
            DecryptedAnswer::CommandReply {
                endpoint: 2,
                command: 0x24,
                tl_status: 0x03,
                data: &[0x12, 0x34],
            }
        );
    }

    #[test]
    fn answer_parser_rejects_wrong_prefix_short_headers_and_endpoint_mismatch() {
        assert_eq!(
            parse_decrypted_answer(0xF0, &[0; 12]),
            Err(AnswerParseError::UnknownPrefix)
        );
        assert_eq!(
            parse_decrypted_answer(0x01, &[0; 14]),
            Err(AnswerParseError::InvalidAttachHeader)
        );
        assert_eq!(
            parse_decrypted_answer(0x02, &[1, 1, 0x40]),
            Err(AnswerParseError::TooShort)
        );
        assert_eq!(
            parse_decrypted_answer(0x02, &[2, 1, 0]),
            Err(AnswerParseError::EndpointMismatch {
                expected: 1,
                observed: 2,
            })
        );
    }

    #[test]
    fn host_clock_uses_address_minus_24us_and_reanchors() {
        let mut clock = HostClockDiscipline::new();
        assert_eq!(
            clock.observe_radio_address(10_024, 1_000_000),
            ClockUpdate::Initialized { offset_us: 990_000 }
        );
        assert_eq!(
            clock.observe_radio_address(12_024, 1_002_000),
            ClockUpdate::Accepted { offset_us: 990_000 }
        );
        assert_eq!(clock.to_host_time(20_000), Some(1_010_000));
    }

    #[test]
    fn host_clock_translation_requires_fresh_non_future_anchor() {
        let mut clock = HostClockDiscipline::new();
        let _ = clock.observe_radio_address(10_024, 1_000_000);
        assert_eq!(clock.to_host_time_fresh(10_000, 0), Some(1_000_000));
        assert_eq!(clock.to_host_time_fresh(10_500, 500), Some(1_000_500));
        assert_eq!(clock.to_host_time_fresh(10_501, 500), None);
        assert_eq!(clock.to_host_time_fresh(9_999, 500), None);
        assert_eq!(clock.to_host_time_fresh(10_500, 0), None);
    }

    #[test]
    fn host_clock_rejects_drift_but_keeps_last_good_offset() {
        let mut clock = HostClockDiscipline::new();
        let _ = clock.observe_radio_address(10_024, 1_000_000);
        assert_eq!(
            clock.observe_radio_address(12_024, 1_005_000),
            ClockUpdate::Rejected(ClockReject::DriftExceeded)
        );
        assert_eq!(clock.offset_us(), Some(990_000));
        assert_eq!(clock.rejected_samples(), 1);
    }

    #[test]
    fn host_clock_extends_48bit_wrap() {
        let mut clock = HostClockDiscipline::new();
        let near_wrap = HOST_TIME_MASK - 999;
        let _ = clock.observe_radio_address(10_024, near_wrap);
        assert!(matches!(
            clock.observe_radio_address(12_024, 1_000),
            ClockUpdate::Accepted { .. }
        ));
        assert_eq!(clock.last_host_extended_us(), Some((1u64 << 48) + 1_000));
    }

    #[test]
    fn timer32_extends_wrap_and_tolerates_small_out_of_order_reads() {
        let mut timer = Timer32Extender::new();
        assert_eq!(
            timer.extend(u32::MAX - 10),
            ((u32::MAX - 10) as u64, TimerExtendEvent::FirstSample)
        );
        assert_eq!(
            timer.extend(5),
            ((1u64 << 32) + 5, TimerExtendEvent::Wrapped)
        );
        assert_eq!(
            timer.extend(3),
            ((1u64 << 32) + 3, TimerExtendEvent::OutOfOrder)
        );
        assert_eq!(
            timer.extend(u32::MAX - 2),
            ((u32::MAX - 2) as u64, TimerExtendEvent::LatePreviousEpoch)
        );
        assert_eq!(timer.extend(10).0, (1u64 << 32) + 10);
    }

    #[test]
    fn seek_channel_dwells_75ms_on_each_of_three_channels() {
        let client = AppClient::new([0; 4], [0; 8], [0; 4], 1_000);
        assert_eq!(client.seek_channel_at(1_000), 0);
        assert_eq!(client.seek_channel_at(75_999), 0);
        assert_eq!(client.seek_channel_at(76_000), 17);
        assert_eq!(client.seek_channel_at(151_000), 36);
        assert_eq!(client.seek_channel_at(226_000), 0);
    }

    #[test]
    fn client_acquires_beacon_and_builds_attach_request() {
        let link = [0x3D, 0, 0, 0];
        let device_id = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80];
        let controller_type = [0x01, 0x11, 0x01, 0x13];
        let mut client = AppClient::new(link, device_id, controller_type, 0);
        let body = make_beacon_body(all_channels_map().raw_mask(), 11, 1, 500_000, &[0; 12]);
        let receipt = client.on_beacon(APP_S0_BEACON, &body, 10_024, 17).unwrap();
        assert_eq!(receipt.channel_for_received_beacon, 17);
        assert_eq!(receipt.channel_for_next_slot, 22);
        assert_eq!(receipt.answer.prefix, 0x01);
        assert_eq!(receipt.answer.offset_us, 350);
        assert_eq!(client.phase(), ClientPhase::Tracking);
        assert_eq!(client.attach_request().bytes[0..2], [0, 1]);
        assert_eq!(client.attach_request().hand(), 1);
    }

    #[test]
    fn new_mask_applies_next_slot_and_invalid_mask_keeps_previous() {
        let mut client = AppClient::new([0x3D, 0, 0, 0], [0; 8], [0; 4], 0);
        let all = all_channels_map();
        let first = make_beacon_body(all.raw_mask(), 11, 1, 500_000, &[0; 12]);
        let _ = client.on_beacon(APP_S0_BEACON, &first, 10_024, 17).unwrap();

        let excluded = ((1u64 << 10) - 1) << (10 + 3);
        let masked = all.raw_mask() & !excluded;
        let second = make_beacon_body(masked, 22, 1, 502_000, &[0; 12]);
        let receipt = client
            .on_beacon(APP_S0_BEACON, &second, 12_024, 22)
            .unwrap();
        assert_eq!(receipt.channel_for_received_beacon, 22);
        assert_eq!(receipt.channel_for_next_slot, 33);
        assert!(receipt.mask_changed);
        assert!(receipt.mask_accepted);

        let invalid = make_beacon_body(0, 33, 1, 504_000, &[0; 12]);
        let receipt = client
            .on_beacon(APP_S0_BEACON, &invalid, 14_024, 33)
            .unwrap();
        assert!(!receipt.mask_accepted);
        assert_eq!(receipt.channel_for_next_slot, 7);
        assert_eq!(
            client.channel_map(),
            Some(ChannelMap::from_raw_mask(masked).unwrap())
        );
    }

    #[test]
    fn rejects_beacon_received_on_unexpected_hop_channel_without_state_change() {
        let mut client = AppClient::new([0x3D, 0, 0, 0], [0; 8], [0; 4], 0);
        let first = make_beacon_body(all_channels_map().raw_mask(), 11, 1, 500_000, &[0; 12]);
        let _ = client.on_beacon(APP_S0_BEACON, &first, 10_024, 17).unwrap();

        let second = make_beacon_body(all_channels_map().raw_mask(), 22, 1, 502_000, &[0; 12]);
        assert_eq!(
            client.on_beacon(APP_S0_BEACON, &second, 12_024, 23),
            Err(ClientError::ObservedChannelMismatch {
                expected: 22,
                observed: 23,
            })
        );
        assert_eq!(client.raw_hop_index(), Some(11));
        assert_eq!(client.missed_since_beacon(), 0);
    }

    #[test]
    fn duplicate_accept_does_not_reassign_an_attached_client() {
        let device_id = [9, 8, 7, 6, 5, 4, 3, 2];
        let mut client = AppClient::new([0x3D, 0, 0, 0], device_id, [0, 0, 1, 0], 0);
        let mut accept = [0u8; 12];
        accept[0..3].copy_from_slice(&[1, 0, 2]);
        accept[3..11].copy_from_slice(&device_id);
        accept[11] = 2;
        let first = make_beacon_body(all_channels_map().raw_mask(), 17, 1, 1_000, &accept);
        let _ = client.on_beacon(APP_S0_BEACON, &first, 5_024, 17).unwrap();
        assert_eq!(client.attachment(), Attachment::Assigned { endpoint: 2 });

        accept[11] = 4;
        let repeated = make_beacon_body(all_channels_map().raw_mask(), 28, 1, 3_000, &accept);
        let receipt = client
            .on_beacon(APP_S0_BEACON, &repeated, 7_024, 28)
            .unwrap();
        assert_eq!(receipt.attached_now, None);
        assert_eq!(client.attachment(), Attachment::Assigned { endpoint: 2 });
        assert_eq!(receipt.answer.prefix, 0x03);
    }

    #[test]
    fn matching_accept_assigns_endpoint_response_slot() {
        let device_id = [9, 8, 7, 6, 5, 4, 3, 2];
        let mut client = AppClient::new([0x3D, 0, 0, 0], device_id, [0, 0, 1, 0], 0);
        let mut accept = [0u8; 12];
        accept[0..3].copy_from_slice(&[1, 0, 2]);
        accept[3..11].copy_from_slice(&device_id);
        accept[11] = 2;
        let body = make_beacon_body(all_channels_map().raw_mask(), 17, 1, 1_000, &accept);
        let receipt = client.on_beacon(APP_S0_BEACON, &body, 5_024, 17).unwrap();
        assert_eq!(receipt.attached_now, Some(2));
        assert_eq!(receipt.answer.prefix, 0x03);
        assert_eq!(receipt.answer.offset_us, 875);
        assert_eq!(
            receipt.answer.kind,
            AnswerKind::EndpointAnswer { endpoint: 2 }
        );
    }

    #[test]
    fn receive_window_and_deadline_enforcement() {
        let mut client = AppClient::new([0x3D, 0, 0, 0], [0; 8], [0; 4], 0);
        let body = make_beacon_body(all_channels_map().raw_mask(), 11, 1, 500_000, &[0; 12]);
        let _ = client.on_beacon(APP_S0_BEACON, &body, 10_024, 17).unwrap();

        let window = client.next_receive_window().unwrap();
        assert_eq!(window.expected_on_air_us, 12_000);
        assert_eq!(window.opens_at_us, 11_900);
        assert_eq!(window.closes_at_us, 12_300);

        let schedule = client
            .schedule_answer(10_178, RadioTiming::RESEARCH_BASELINE)
            .unwrap();
        assert_eq!(schedule.on_air_deadline_us, 10_350);
        assert_eq!(schedule.timer_compare_us, 10_310);
        assert_eq!(schedule.latest_safe_arm_us, 10_290);
        assert_eq!(schedule.lead_to_timer_compare_us, 132);
        assert_eq!(
            client.schedule_answer(10_291, RadioTiming::RESEARCH_BASELINE),
            Err(ScheduleError::TooLate)
        );
    }

    #[test]
    fn more_than_24_missed_beacons_returns_to_seek_and_clears_attachment() {
        let device_id = [1, 1, 1, 1, 1, 1, 1, 1];
        let mut client = AppClient::new([0x3D, 0, 0, 0], device_id, [0; 4], 0);
        let mut accept = [0u8; 12];
        accept[..3].copy_from_slice(&[1, 0, 2]);
        accept[3..11].copy_from_slice(&device_id);
        accept[11] = 1;
        let body = make_beacon_body(all_channels_map().raw_mask(), 11, 1, 500_000, &accept);
        let _ = client.on_beacon(APP_S0_BEACON, &body, 10_024, 17).unwrap();

        assert!(matches!(
            client.on_missed_beacons(24).unwrap(),
            MissResult::StillTracking {
                missed_total: 24,
                ..
            }
        ));
        assert_eq!(client.phase(), ClientPhase::Tracking);
        assert_eq!(client.on_missed_beacons(1).unwrap(), MissResult::LinkLost);
        assert_eq!(client.phase(), ClientPhase::Seeking);
        assert_eq!(client.attachment(), Attachment::Unattached);
        assert_eq!(client.clock().offset_us(), None);
    }

    #[test]
    fn app_nonce_uses_slot_time_and_little_endian_interval() {
        let nonce = app_nonce(0x0102_0304_0506, 2, 0x1234);
        let expected_time = 0x0102_0304_0506u64 + 4_000;
        assert_eq!(&nonce[..5], &[0; 5]);
        assert_eq!(&nonce[5..11], &expected_time.to_le_bytes()[..6]);
        assert_eq!(&nonce[11..], &[0x34, 0x12]);
        assert_eq!(app_aad(0x04), [0x00]);
        assert_eq!(app_aad(0xFF), [0xE3]);
    }

    #[test]
    fn rfc3610_ccm_known_answer_vector_1() {
        type RfcCcm = Ccm<Aes128, ccm::consts::U8, U13>;
        let key = [
            0xC0, 0xC1, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xCB, 0xCC, 0xCD,
            0xCE, 0xCF,
        ];
        let nonce = [
            0x00, 0x00, 0x00, 0x03, 0x02, 0x01, 0x00, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5,
        ];
        let aad = [0, 1, 2, 3, 4, 5, 6, 7];
        let mut message = [
            0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15,
            0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E,
        ];
        let cipher = RfcCcm::new_from_slice(&key).unwrap();
        let tag = cipher
            .encrypt_in_place_detached(
                ccm::aead::generic_array::GenericArray::from_slice(&nonce),
                &aad,
                &mut message,
            )
            .unwrap();
        assert_eq!(
            message,
            [
                0x58, 0x8C, 0x97, 0x9A, 0x61, 0xC6, 0x63, 0xD2, 0xF0, 0x66, 0xD0, 0xC2, 0xC0, 0xF9,
                0x89, 0x80, 0x6D, 0x5F, 0x6B, 0x61, 0xDA, 0xC3, 0x84,
            ]
        );
        assert_eq!(
            tag.as_slice(),
            &[0x17, 0xE8, 0xD1, 0x2C, 0xFD, 0xF9, 0x26, 0xE0]
        );
    }

    #[test]
    fn app_ccm_uses_four_byte_mic_and_rejects_tampering() {
        let key = [0x11u8; LINK_KEY_LEN];
        let nonce = app_nonce(1_000_000, 0, 2);
        let original = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];
        let mut encrypted = original;
        let mic = encrypt_answer(&key, &nonce, APP_S0_BEACON, &mut encrypted).unwrap();
        assert_ne!(encrypted, original);

        let mut opened = encrypted;
        decrypt_answer(&key, &nonce, APP_S0_BEACON, &mut opened, &mic).unwrap();
        assert_eq!(opened, original);

        let mut corrupted = encrypted;
        corrupted[0] ^= 1;
        assert_eq!(
            decrypt_answer(&key, &nonce, APP_S0_BEACON, &mut corrupted, &mic),
            Err(CcmError::AuthenticationFailed)
        );
    }
}
