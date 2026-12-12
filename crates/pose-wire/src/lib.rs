#![no_std]

//! Internal Linux-VIO-computer to controller-MCU transport.
//!
//! This crate deliberately does not implement or claim compatibility with
//! Meta's proprietary controller radio protocol.

pub const FRAME_LEN: usize = 54;
pub const CRC_OFFSET: usize = 52;
pub const SYNC_BYTES: [u8; 2] = [0x55, 0xAA];

pub const STATUS_VIO_VALID: u8 = 1 << 0;
pub const STATUS_FSYNC_LOCKED: u8 = 1 << 1;
const STATUS_KNOWN_MASK: u8 = STATUS_VIO_VALID | STATUS_FSYNC_LOCKED;

/// A decoded pose sample. All scalar fields are decoded explicitly as
/// little-endian IEEE-754 binary32 values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PoseFrame {
    pub sequence: u8,
    pub status: u8,
    /// Linux CLOCK_MONOTONIC timestamp in nanoseconds, in the sender's clock domain.
    pub timestamp_ns: u64,
    pub position_m: [f32; 3],
    /// Hamilton quaternion in x, y, z, w order.
    pub orientation_xyzw: [f32; 4],
    pub velocity_mps: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    WrongLength,
    BadSync,
    BadCrc,
    ReservedStatusBitsSet,
    NonFiniteValue,
    DegenerateQuaternion,
}

/// CRC-16/CCITT-FALSE: poly=0x1021, init=0xFFFF, refin=false,
/// refout=false, xorout=0.
pub fn crc16_ccitt_false(bytes: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &byte in bytes {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            crc = if (crc & 0x8000) != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Decode exactly one version-1 internal pose frame.
///
/// Layout: sync[0..2], sequence[2], status[3], timestamp_ns[4..12],
/// position[12..24], quaternion[24..40], velocity[40..52], CRC[52..54].
pub fn decode_frame(bytes: &[u8]) -> Result<PoseFrame, DecodeError> {
    if bytes.len() != FRAME_LEN {
        return Err(DecodeError::WrongLength);
    }
    if bytes[0..2] != SYNC_BYTES {
        return Err(DecodeError::BadSync);
    }

    let expected_crc = u16::from_le_bytes([bytes[CRC_OFFSET], bytes[CRC_OFFSET + 1]]);
    let actual_crc = crc16_ccitt_false(&bytes[..CRC_OFFSET]);
    if expected_crc != actual_crc {
        return Err(DecodeError::BadCrc);
    }

    let status = bytes[3];
    if status & !STATUS_KNOWN_MASK != 0 {
        return Err(DecodeError::ReservedStatusBitsSet);
    }

    let timestamp_ns = u64::from_le_bytes([
        bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11],
    ]);
    let position_m = [
        read_f32(bytes, 12),
        read_f32(bytes, 16),
        read_f32(bytes, 20),
    ];
    let orientation_xyzw = [
        read_f32(bytes, 24),
        read_f32(bytes, 28),
        read_f32(bytes, 32),
        read_f32(bytes, 36),
    ];
    let velocity_mps = [
        read_f32(bytes, 40),
        read_f32(bytes, 44),
        read_f32(bytes, 48),
    ];

    if position_m
        .iter()
        .chain(orientation_xyzw.iter())
        .chain(velocity_mps.iter())
        .any(|v| !v.is_finite())
    {
        return Err(DecodeError::NonFiniteValue);
    }

    let quaternion_norm_squared = orientation_xyzw.iter().map(|v| v * v).sum::<f32>();
    if !quaternion_norm_squared.is_finite() || quaternion_norm_squared <= 1.0e-12 {
        return Err(DecodeError::DegenerateQuaternion);
    }

    Ok(PoseFrame {
        sequence: bytes[2],
        status,
        timestamp_ns,
        position_m,
        orientation_xyzw,
        velocity_mps,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncodeError {
    ReservedStatusBitsSet,
    NonFiniteValue,
    DegenerateQuaternion,
}

/// Encode a validated pose as the version-1 54-byte UART frame.
///
/// The returned bytes can be written directly to the Linux-to-MCU UART.
/// This is in the shared no_std crate so sender and receiver use one layout
/// and one CRC implementation.
pub fn encode_frame(frame: &PoseFrame) -> Result<[u8; FRAME_LEN], EncodeError> {
    if frame.status & !STATUS_KNOWN_MASK != 0 {
        return Err(EncodeError::ReservedStatusBitsSet);
    }

    if frame
        .position_m
        .iter()
        .chain(frame.orientation_xyzw.iter())
        .chain(frame.velocity_mps.iter())
        .any(|value| !value.is_finite())
    {
        return Err(EncodeError::NonFiniteValue);
    }

    let quaternion_norm_squared = frame
        .orientation_xyzw
        .iter()
        .map(|value| value * value)
        .sum::<f32>();
    if !quaternion_norm_squared.is_finite() || quaternion_norm_squared <= 1.0e-12 {
        return Err(EncodeError::DegenerateQuaternion);
    }

    let mut bytes = [0u8; FRAME_LEN];
    bytes[0..2].copy_from_slice(&SYNC_BYTES);
    bytes[2] = frame.sequence;
    bytes[3] = frame.status;
    bytes[4..12].copy_from_slice(&frame.timestamp_ns.to_le_bytes());

    for (index, value) in frame.position_m.iter().enumerate() {
        let offset = 12 + index * 4;
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (index, value) in frame.orientation_xyzw.iter().enumerate() {
        let offset = 24 + index * 4;
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (index, value) in frame.velocity_mps.iter().enumerate() {
        let offset = 40 + index * 4;
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    let crc = crc16_ccitt_false(&bytes[..CRC_OFFSET]);
    bytes[CRC_OFFSET..].copy_from_slice(&crc.to_le_bytes());
    Ok(bytes)
}

fn read_f32(bytes: &[u8], offset: usize) -> f32 {
    f32::from_bits(u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]))
}

/// Extrapolate position using an elapsed interval measured entirely by the
/// MCU's local timer. Returns None for invalid VIO data or an over-age sample.
///
/// Do not derive elapsed_us by subtracting an MCU timestamp from the Linux
/// CLOCK_MONOTONIC timestamp carried in PoseFrame; those are different clocks
/// until an explicit clock-synchronization model has been implemented.
pub fn extrapolate_position(
    frame: &PoseFrame,
    elapsed_us: u32,
    max_elapsed_us: u32,
) -> Option<[f32; 3]> {
    if frame.status & STATUS_VIO_VALID == 0 || elapsed_us > max_elapsed_us {
        return None;
    }

    let dt_seconds = elapsed_us as f32 * 1.0e-6;
    let predicted = [
        frame.position_m[0] + frame.velocity_mps[0] * dt_seconds,
        frame.position_m[1] + frame.velocity_mps[1] * dt_seconds,
        frame.position_m[2] + frame.velocity_mps[2] * dt_seconds,
    ];

    if predicted.iter().all(|v| v.is_finite()) {
        Some(predicted)
    } else {
        None
    }
}

/// Classification of an observed 8-bit frame sequence number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SequenceEvent {
    First { sequence: u8 },
    InOrder { sequence: u8 },
    Gap { sequence: u8, missing: u8 },
    Duplicate { sequence: u8 },
    OutOfOrder { sequence: u8, behind: u8 },
}

/// Tracks sequence continuity independently of frame decoding and transport.
///
/// Forward modular deltas in 1..=127 are progress. A delta of 128 or more is
/// old/out-of-order; this half-range rule assumes fewer than 128 frames can be
/// outstanding.
pub struct SequenceTracker {
    last_sequence: Option<u8>,
    received_frames: u32,
    missing_frames: u32,
    duplicates: u32,
    out_of_order: u32,
}

impl SequenceTracker {
    pub const fn new() -> Self {
        Self {
            last_sequence: None,
            received_frames: 0,
            missing_frames: 0,
            duplicates: 0,
            out_of_order: 0,
        }
    }

    pub fn observe(&mut self, sequence: u8) -> SequenceEvent {
        self.received_frames = self.received_frames.saturating_add(1);
        let Some(last) = self.last_sequence else {
            self.last_sequence = Some(sequence);
            return SequenceEvent::First { sequence };
        };

        let delta = sequence.wrapping_sub(last);
        match delta {
            0 => {
                self.duplicates = self.duplicates.saturating_add(1);
                SequenceEvent::Duplicate { sequence }
            }
            1 => {
                self.last_sequence = Some(sequence);
                SequenceEvent::InOrder { sequence }
            }
            2..=127 => {
                let missing = delta - 1;
                self.missing_frames = self.missing_frames.saturating_add(missing as u32);
                self.last_sequence = Some(sequence);
                SequenceEvent::Gap { sequence, missing }
            }
            _ => {
                let behind = last.wrapping_sub(sequence);
                self.out_of_order = self.out_of_order.saturating_add(1);
                SequenceEvent::OutOfOrder { sequence, behind }
            }
        }
    }

    pub const fn last_sequence(&self) -> Option<u8> {
        self.last_sequence
    }

    pub const fn received_frames(&self) -> u32 {
        self.received_frames
    }

    pub const fn missing_frames(&self) -> u32 {
        self.missing_frames
    }

    pub const fn duplicates(&self) -> u32 {
        self.duplicates
    }

    pub const fn out_of_order(&self) -> u32 {
        self.out_of_order
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

impl Default for SequenceTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Incremental fixed-frame decoder for a UART byte stream.
///
/// On a malformed candidate it searches the buffered bytes for the next sync
/// word and retains any partial candidate. It never reads beyond its fixed
/// 54-byte buffer and does not allocate.
pub struct StreamDecoder {
    buffer: [u8; FRAME_LEN],
    len: usize,
    accepted_frames: u32,
    rejected_candidates: u32,
}

impl StreamDecoder {
    pub const fn new() -> Self {
        Self {
            buffer: [0; FRAME_LEN],
            len: 0,
            accepted_frames: 0,
            rejected_candidates: 0,
        }
    }

    pub fn push(&mut self, byte: u8) -> Option<PoseFrame> {
        if self.len == 0 {
            if byte == SYNC_BYTES[0] {
                self.buffer[0] = byte;
                self.len = 1;
            }
            return None;
        }

        if self.len == 1 && byte != SYNC_BYTES[1] {
            if byte == SYNC_BYTES[0] {
                self.buffer[0] = byte;
            } else {
                self.len = 0;
            }
            return None;
        }

        self.buffer[self.len] = byte;
        self.len += 1;
        if self.len < FRAME_LEN {
            return None;
        }

        match decode_frame(&self.buffer) {
            Ok(frame) => {
                self.len = 0;
                self.accepted_frames = self.accepted_frames.wrapping_add(1);
                Some(frame)
            }
            Err(_) => {
                self.rejected_candidates = self.rejected_candidates.wrapping_add(1);
                self.resync();
                None
            }
        }
    }

    pub const fn accepted_frames(&self) -> u32 {
        self.accepted_frames
    }

    pub const fn rejected_candidates(&self) -> u32 {
        self.rejected_candidates
    }

    pub fn reset(&mut self) {
        self.len = 0;
        self.accepted_frames = 0;
        self.rejected_candidates = 0;
    }

    fn resync(&mut self) {
        let mut next_sync = None;
        let mut index = 1;
        while index + 1 < FRAME_LEN {
            if self.buffer[index] == SYNC_BYTES[0] && self.buffer[index + 1] == SYNC_BYTES[1] {
                next_sync = Some(index);
                break;
            }
            index += 1;
        }

        if let Some(start) = next_sync {
            self.buffer.copy_within(start..FRAME_LEN, 0);
            self.len = FRAME_LEN - start;
        } else if self.buffer[FRAME_LEN - 1] == SYNC_BYTES[0] {
            self.buffer[0] = SYNC_BYTES[0];
            self.len = 1;
        } else {
            self.len = 0;
        }
    }
}

impl Default for StreamDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod tests {
    use super::*;

    fn put_f32(frame: &mut [u8; FRAME_LEN], offset: usize, value: f32) {
        frame[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn refresh_crc(frame: &mut [u8; FRAME_LEN]) {
        let crc = crc16_ccitt_false(&frame[..CRC_OFFSET]);
        frame[CRC_OFFSET..].copy_from_slice(&crc.to_le_bytes());
    }

    fn sample_pose() -> PoseFrame {
        PoseFrame {
            sequence: 7,
            status: STATUS_VIO_VALID | STATUS_FSYNC_LOCKED,
            timestamp_ns: 123_456_789,
            position_m: [1.25, -2.5, 3.75],
            orientation_xyzw: [0.0, 0.0, 0.0, 1.0],
            velocity_mps: [0.25, -0.5, 1.0],
        }
    }

    fn golden_frame() -> [u8; FRAME_LEN] {
        let hex = include_str!("../test-vectors/pose-v1-golden.hex").trim();
        assert_eq!(hex.len(), FRAME_LEN * 2);
        let mut bytes = [0u8; FRAME_LEN];
        for (index, byte) in bytes.iter_mut().enumerate() {
            let high = hex.as_bytes()[index * 2];
            let low = hex.as_bytes()[index * 2 + 1];
            *byte = (hex_nibble(high) << 4) | hex_nibble(low);
        }
        bytes
    }

    fn hex_nibble(value: u8) -> u8 {
        match value {
            b'0'..=b'9' => value - b'0',
            b'a'..=b'f' => value - b'a' + 10,
            b'A'..=b'F' => value - b'A' + 10,
            _ => panic!("invalid hex digit in committed golden frame"),
        }
    }

    fn sample_frame() -> [u8; FRAME_LEN] {
        let mut frame = [0u8; FRAME_LEN];
        frame[0..2].copy_from_slice(&SYNC_BYTES);
        frame[2] = 7;
        frame[3] = STATUS_VIO_VALID | STATUS_FSYNC_LOCKED;
        frame[4..12].copy_from_slice(&123_456_789u64.to_le_bytes());
        put_f32(&mut frame, 12, 1.25);
        put_f32(&mut frame, 16, -2.5);
        put_f32(&mut frame, 20, 3.75);
        put_f32(&mut frame, 24, 0.0);
        put_f32(&mut frame, 28, 0.0);
        put_f32(&mut frame, 32, 0.0);
        put_f32(&mut frame, 36, 1.0);
        put_f32(&mut frame, 40, 0.25);
        put_f32(&mut frame, 44, -0.5);
        put_f32(&mut frame, 48, 1.0);
        refresh_crc(&mut frame);
        frame
    }

    #[test]
    fn encoder_matches_committed_cross_language_golden_vector() {
        let encoded = encode_frame(&sample_pose()).unwrap();
        assert_eq!(encoded, golden_frame());
        assert_eq!(decode_frame(&encoded).unwrap(), sample_pose());
    }

    #[test]
    fn encoder_rejects_reserved_status_non_finite_and_degenerate_quaternion() {
        let mut pose = sample_pose();
        pose.status |= 0x80;
        assert_eq!(encode_frame(&pose), Err(EncodeError::ReservedStatusBitsSet));

        let mut pose = sample_pose();
        pose.position_m[1] = f32::NAN;
        assert_eq!(encode_frame(&pose), Err(EncodeError::NonFiniteValue));

        let mut pose = sample_pose();
        pose.orientation_xyzw = [0.0; 4];
        assert_eq!(encode_frame(&pose), Err(EncodeError::DegenerateQuaternion));
    }

    #[test]
    fn sequence_tracker_handles_wrap_gap_duplicates_and_old_frames() {
        let mut tracker = SequenceTracker::new();
        assert_eq!(tracker.observe(254), SequenceEvent::First { sequence: 254 });
        assert_eq!(
            tracker.observe(255),
            SequenceEvent::InOrder { sequence: 255 }
        );
        assert_eq!(tracker.observe(0), SequenceEvent::InOrder { sequence: 0 });
        assert_eq!(tracker.observe(0), SequenceEvent::Duplicate { sequence: 0 });
        assert_eq!(
            tracker.observe(255),
            SequenceEvent::OutOfOrder {
                sequence: 255,
                behind: 1,
            }
        );
        assert_eq!(
            tracker.observe(2),
            SequenceEvent::Gap {
                sequence: 2,
                missing: 1,
            }
        );
        assert_eq!(tracker.last_sequence(), Some(2));
        assert_eq!(tracker.received_frames(), 6);
        assert_eq!(tracker.missing_frames(), 1);
        assert_eq!(tracker.duplicates(), 1);
        assert_eq!(tracker.out_of_order(), 1);
    }

    #[test]
    fn stream_decoder_recovers_after_one_dropped_byte() {
        let mut damaged = sample_frame();
        damaged.copy_within(21..FRAME_LEN, 20);
        let next = sample_frame();
        let mut decoder = StreamDecoder::new();
        let mut decoded = 0;

        for byte in damaged[..FRAME_LEN - 1].iter().chain(next.iter()) {
            if decoder.push(*byte).is_some() {
                decoded += 1;
            }
        }

        assert_eq!(decoded, 1);
        assert_eq!(decoder.rejected_candidates(), 1);
        assert_eq!(decoder.accepted_frames(), 1);
    }

    #[test]
    fn crc16_ccitt_false_check_vector() {
        assert_eq!(crc16_ccitt_false(b"123456789"), 0x29B1);
    }

    #[test]
    fn frame_length_is_54_bytes() {
        assert_eq!(FRAME_LEN, 54);
        assert_eq!(CRC_OFFSET, 52);
    }

    #[test]
    fn decodes_all_fields_and_little_endian_values() {
        let bytes = sample_frame();
        let frame = decode_frame(&bytes).unwrap();
        assert_eq!(frame.sequence, 7);
        assert_eq!(frame.timestamp_ns, 123_456_789);
        assert_eq!(frame.position_m, [1.25, -2.5, 3.75]);
        assert_eq!(frame.orientation_xyzw, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(frame.velocity_mps, [0.25, -0.5, 1.0]);
    }

    #[test]
    fn rejects_wrong_length_and_bad_sync() {
        let bytes = sample_frame();
        assert_eq!(
            decode_frame(&bytes[..FRAME_LEN - 1]),
            Err(DecodeError::WrongLength)
        );
        let mut bad = bytes;
        bad[0] = 0;
        assert_eq!(decode_frame(&bad), Err(DecodeError::BadSync));
    }

    #[test]
    fn rejects_bad_crc() {
        let mut bytes = sample_frame();
        bytes[17] ^= 0x40;
        assert_eq!(decode_frame(&bytes), Err(DecodeError::BadCrc));
    }

    #[test]
    fn rejects_reserved_status_bits() {
        let mut bytes = sample_frame();
        bytes[3] |= 0x80;
        refresh_crc(&mut bytes);
        assert_eq!(
            decode_frame(&bytes),
            Err(DecodeError::ReservedStatusBitsSet)
        );
    }

    #[test]
    fn rejects_non_finite_vectors() {
        let mut bytes = sample_frame();
        put_f32(&mut bytes, 12, f32::INFINITY);
        refresh_crc(&mut bytes);
        assert_eq!(decode_frame(&bytes), Err(DecodeError::NonFiniteValue));
    }

    #[test]
    fn rejects_degenerate_quaternion() {
        let mut bytes = sample_frame();
        for offset in [24, 28, 32, 36] {
            put_f32(&mut bytes, offset, 0.0);
        }
        refresh_crc(&mut bytes);
        assert_eq!(decode_frame(&bytes), Err(DecodeError::DegenerateQuaternion));
    }

    #[test]
    fn stream_decoder_accepts_fragmented_frame() {
        let bytes = sample_frame();
        let mut decoder = StreamDecoder::new();
        let mut decoded = None;
        for byte in bytes {
            if let Some(frame) = decoder.push(byte) {
                decoded = Some(frame);
            }
        }
        assert_eq!(decoded.unwrap().sequence, 7);
        assert_eq!(decoder.accepted_frames(), 1);
        assert_eq!(decoder.rejected_candidates(), 0);
    }

    #[test]
    fn stream_decoder_recovers_after_noise_and_bad_crc() {
        let mut bad = sample_frame();
        bad[CRC_OFFSET] ^= 0x01;
        let good = sample_frame();
        let mut decoder = StreamDecoder::new();
        for byte in [0x00, 0x7F, 0x55, 0x00] {
            let _ = decoder.push(byte);
        }
        for byte in bad {
            let _ = decoder.push(byte);
        }
        let mut decoded = None;
        for byte in good {
            if let Some(frame) = decoder.push(byte) {
                decoded = Some(frame);
            }
        }
        assert_eq!(decoded.unwrap().sequence, 7);
        assert_eq!(decoder.rejected_candidates(), 1);
        assert_eq!(decoder.accepted_frames(), 1);
    }

    #[test]
    fn decodes_back_to_back_frames() {
        let bytes = sample_frame();
        let mut decoder = StreamDecoder::new();
        let mut count = 0;
        for byte in bytes.iter().chain(bytes.iter()) {
            if decoder.push(*byte).is_some() {
                count += 1;
            }
        }
        assert_eq!(count, 2);
    }

    #[test]
    fn extrapolation_requires_valid_and_fresh_pose() {
        let bytes = sample_frame();
        let frame = decode_frame(&bytes).unwrap();
        let predicted = extrapolate_position(&frame, 10_000, 20_000).unwrap();
        assert_eq!(predicted, [1.2525, -2.505, 3.76]);
        assert_eq!(extrapolate_position(&frame, 20_001, 20_000), None);

        let mut invalid_bytes = bytes;
        invalid_bytes[3] = STATUS_FSYNC_LOCKED;
        refresh_crc(&mut invalid_bytes);
        let invalid_pose = decode_frame(&invalid_bytes).unwrap();
        assert_eq!(extrapolate_position(&invalid_pose, 1_000, 20_000), None);
    }
}
