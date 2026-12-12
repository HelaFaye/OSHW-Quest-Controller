#![no_std]

//! Partial parser for the Quest 3 Touch Plus static reverse-engineering profile.
//! Source basis: TouchFrame at the pinned commit archived in this repository.
//! This is separate from the Quest 2 v1.9.2 quest-app-link profile. It is not a
//! radio driver, live-capture validation, or a Touch Pro / Starlet implementation.
//! Unknown fields remain opaque.

pub const CONNECT_REQUEST_PREFIX: u8 = 0x01;
pub const CONNECT_REQUEST_LEN: usize = 25;
pub const CONNECT_REQUEST_FORMAT: u8 = 0x11;
pub const APP_S0: u8 = 0x04;
pub const HOST_BEACON_PREFIX: u8 = 0xF0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    WrongPrefix,
    WrongLength,
    WrongMessageType,
    UnsupportedFormat,
    SlotOutOfRange,
    TruncatedTransportHeader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
    Unconfirmed(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnectionRequest {
    pub device_id: u64,
    pub version_major: u8,
    pub version_minor: u8,
    pub hand_raw: u8,
    pub board_id: u8,
    pub slots_requested: u8,
    pub steady_state_iv: u64,
    /// Source RE marks bytes 23 and 24 unknown.
    pub unknown_tail: [u8; 2],
}

impl ConnectionRequest {
    pub const fn hand(&self) -> Hand {
        match self.hand_raw {
            0 => Hand::Left,
            1 => Hand::Right,
            value => Hand::Unconfirmed(value),
        }
    }

    pub const fn requests_supported_slot_count(&self) -> bool {
        self.slots_requested == 1 || self.slots_requested == 2
    }

    pub const fn has_documented_version(&self) -> bool {
        self.version_major == 1 && self.version_minor == 23
    }
}

/// Parse the Touch Plus 25-byte connection request on radio prefix 0x01.
pub fn parse_connection_request(prefix: u8, bytes: &[u8]) -> Result<ConnectionRequest, ParseError> {
    if prefix != CONNECT_REQUEST_PREFIX {
        return Err(ParseError::WrongPrefix);
    }
    if bytes.len() != CONNECT_REQUEST_LEN {
        return Err(ParseError::WrongLength);
    }
    if bytes[0] != 0 {
        return Err(ParseError::WrongMessageType);
    }
    if bytes[1] != CONNECT_REQUEST_FORMAT {
        return Err(ParseError::UnsupportedFormat);
    }

    Ok(ConnectionRequest {
        device_id: u64::from_le_bytes([
            bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
        ]),
        version_major: bytes[10],
        version_minor: bytes[11],
        hand_raw: bytes[12],
        board_id: bytes[13],
        slots_requested: bytes[14],
        steady_state_iv: u64::from_le_bytes([
            bytes[15], bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22],
        ]),
        unknown_tail: [bytes[23], bytes[24]],
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControllerUplink<'a> {
    pub slot: u8,
    pub register: u8,
    pub flags: u8,
    pub payload: &'a [u8],
}

impl ControllerUplink<'_> {
    pub const fn sequence(&self) -> u8 {
        self.flags & 0x0F
    }

    pub const fn is_read_response(&self) -> bool {
        self.flags & 0x10 != 0
    }

    pub const fn is_error(&self) -> bool {
        self.flags & 0x20 != 0
    }

    pub const fn is_notification(&self) -> bool {
        self.register == 0 && self.flags & 0x40 != 0
    }

    pub fn notification_chunks(&self) -> Option<NotificationChunkIter<'_>> {
        if self.is_notification() {
            Some(NotificationChunkIter::new(self.payload))
        } else {
            None
        }
    }
}

/// Parse a decrypted connected-link uplink. Prefix is slot+1; plaintext is
/// [slot, TL register, TL flags, TL payload...].
pub fn parse_controller_uplink(
    prefix: u8,
    plaintext: &[u8],
) -> Result<ControllerUplink<'_>, ParseError> {
    if !(0x02..=0x05).contains(&prefix) {
        return Err(ParseError::WrongPrefix);
    }
    if plaintext.len() < 3 {
        return Err(ParseError::TruncatedTransportHeader);
    }
    let expected_slot = prefix - 1;
    let slot = plaintext[0];
    if slot != expected_slot || !(1..=4).contains(&slot) {
        return Err(ParseError::SlotOutOfRange);
    }
    Ok(ControllerUplink {
        slot,
        register: plaintext[1],
        flags: plaintext[2],
        payload: &plaintext[3..],
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotificationChunk<'a> {
    pub notification_id: u8,
    pub fragment_sequence: u8,
    pub is_last_fragment: bool,
    pub is_unfragmented: bool,
    pub payload: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkError {
    TruncatedHeader,
    TruncatedPayload,
}

/// Allocation-free iterator over notification chunks. The 16-bit header is
/// little-endian: ID in bits 0..4 and 11; length in bits 5..10; fragment
/// sequence in bits 12..14; final-fragment flag in bit 15.
pub struct NotificationChunkIter<'a> {
    bytes: &'a [u8],
    offset: usize,
    failed: bool,
}

impl<'a> NotificationChunkIter<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            offset: 0,
            failed: false,
        }
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }
}

impl<'a> Iterator for NotificationChunkIter<'a> {
    type Item = Result<NotificationChunk<'a>, ChunkError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed || self.offset == self.bytes.len() {
            return None;
        }
        if self.remaining() < 2 {
            self.failed = true;
            return Some(Err(ChunkError::TruncatedHeader));
        }
        let header = u16::from_le_bytes([self.bytes[self.offset], self.bytes[self.offset + 1]]);
        self.offset += 2;

        let id = ((header & 0x001F) | ((header >> 6) & 0x0020)) as u8;
        let length = ((header >> 5) & 0x003F) as usize;
        let fragment_sequence = ((header >> 12) & 0x0007) as u8;
        let is_last_fragment = header & 0x8000 != 0;
        let is_unfragmented = header & 0xF000 == 0x8000;

        if self.remaining() < length {
            self.failed = true;
            return Some(Err(ChunkError::TruncatedPayload));
        }
        let payload = &self.bytes[self.offset..self.offset + length];
        self.offset += length;
        Some(Ok(NotificationChunk {
            notification_id: id,
            fragment_sequence,
            is_last_fragment,
            is_unfragmented,
            payload,
        }))
    }
}

/// Maximum combined payload length accepted for one reassembled notification.
///
/// Each on-air chunk advertises at most 63 bytes, and TouchFrame's static RE
/// notes also cap a complete multi-fragment notification at 0x3f bytes.
pub const MAX_REASSEMBLED_NOTIFICATION_LEN: usize = 0x3F;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReassemblyError {
    UnexpectedFragmentStart {
        actual_sequence: u8,
    },
    NotificationIdMismatch {
        expected: u8,
        actual: u8,
    },
    FragmentSequenceMismatch {
        expected: u8,
        actual: u8,
    },
    AggregatePayloadTooLong {
        current_len: usize,
        fragment_len: usize,
        maximum: usize,
    },
    InterruptedByUnfragmentedChunk {
        notification_id: u8,
    },
    FragmentSequenceExhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReassemblyEvent<'a> {
    Pending,
    Complete {
        notification_id: u8,
        payload: &'a [u8],
    },
}

/// Reassembles notification fragments for one controller slot.
///
/// Create one instance per connected controller; fragment state is not shared
/// between slots. A chain starts at sequence 0, retains one notification ID,
/// increments the 3-bit sequence by one, and may contain at most 63 bytes.
/// Any error clears the in-progress chain. The caller should discard the
/// remaining chunks in the current controller notification after an error and
/// resume only when a fresh sequence-0 fragment is received.
///
/// The returned payload borrows this reassembler's fixed buffer and remains
/// valid only until the next push or reset call.
pub struct NotificationReassembler {
    active: bool,
    notification_id: u8,
    next_fragment_sequence: u8,
    len: usize,
    bytes: [u8; MAX_REASSEMBLED_NOTIFICATION_LEN],
}

impl NotificationReassembler {
    pub const fn new() -> Self {
        Self {
            active: false,
            notification_id: 0,
            next_fragment_sequence: 0,
            len: 0,
            bytes: [0; MAX_REASSEMBLED_NOTIFICATION_LEN],
        }
    }

    pub const fn is_pending(&self) -> bool {
        self.active
    }

    /// Consume one parsed chunk from this controller's notification stream.
    ///
    /// An unfragmented chunk is returned immediately. A fragmented chain
    /// returns Pending until its final chunk arrives; Pending means the caller
    /// must stop parsing this controller packet and resume on its next uplink.
    /// Malformed or interrupted chains are discarded and reported as errors.
    pub fn push<'a>(
        &'a mut self,
        chunk: NotificationChunk<'_>,
    ) -> Result<ReassemblyEvent<'a>, ReassemblyError> {
        if chunk.is_unfragmented {
            if self.active {
                self.reset();
                return Err(ReassemblyError::InterruptedByUnfragmentedChunk {
                    notification_id: chunk.notification_id,
                });
            }

            // Each unfragmented record is independent; never append it to the
            // payload of a previously completed notification.
            self.len = 0;
            if let Err(error) = self.append_payload(chunk.payload) {
                self.reset();
                return Err(error);
            }

            return Ok(ReassemblyEvent::Complete {
                notification_id: chunk.notification_id,
                payload: &self.bytes[..self.len],
            });
        }

        if !self.active {
            if chunk.fragment_sequence != 0 {
                return Err(ReassemblyError::UnexpectedFragmentStart {
                    actual_sequence: chunk.fragment_sequence,
                });
            }

            self.notification_id = chunk.notification_id;
            self.len = 0;
            if let Err(error) = self.append_payload(chunk.payload) {
                self.reset();
                return Err(error);
            }

            if chunk.is_last_fragment {
                self.next_fragment_sequence = 0;
                return Ok(ReassemblyEvent::Complete {
                    notification_id: self.notification_id,
                    payload: &self.bytes[..self.len],
                });
            }

            self.active = true;
            self.next_fragment_sequence = 1;
            return Ok(ReassemblyEvent::Pending);
        }

        if chunk.notification_id != self.notification_id {
            let error = ReassemblyError::NotificationIdMismatch {
                expected: self.notification_id,
                actual: chunk.notification_id,
            };
            self.reset();
            return Err(error);
        }

        if chunk.fragment_sequence != self.next_fragment_sequence {
            let error = ReassemblyError::FragmentSequenceMismatch {
                expected: self.next_fragment_sequence,
                actual: chunk.fragment_sequence,
            };
            self.reset();
            return Err(error);
        }

        if let Err(error) = self.append_payload(chunk.payload) {
            self.reset();
            return Err(error);
        }

        if chunk.is_last_fragment {
            self.active = false;
            self.next_fragment_sequence = 0;
            return Ok(ReassemblyEvent::Complete {
                notification_id: self.notification_id,
                payload: &self.bytes[..self.len],
            });
        }

        // The on-air sequence has only three bits. Do not wrap a malformed
        // unfinished chain from sequence 7 back to 0.
        if chunk.fragment_sequence == 7 {
            self.reset();
            return Err(ReassemblyError::FragmentSequenceExhausted);
        }

        self.next_fragment_sequence = chunk.fragment_sequence + 1;
        Ok(ReassemblyEvent::Pending)
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.next_fragment_sequence = 0;
        self.len = 0;
    }

    fn append_payload(&mut self, payload: &[u8]) -> Result<(), ReassemblyError> {
        let current_len = self.len;
        let Some(new_len) = current_len
            .checked_add(payload.len())
            .filter(|length| *length <= MAX_REASSEMBLED_NOTIFICATION_LEN)
        else {
            return Err(ReassemblyError::AggregatePayloadTooLong {
                current_len,
                fragment_len: payload.len(),
                maximum: MAX_REASSEMBLED_NOTIFICATION_LEN,
            });
        };

        self.bytes[current_len..new_len].copy_from_slice(payload);
        self.len = new_len;
        Ok(())
    }
}

impl Default for NotificationReassembler {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImuSample {
    /// 48-bit timestamp in the Touch Plus dongle's translated microsecond clock.
    pub timestamp_us: u64,
    pub accel_raw: [i16; 3],
    pub gyro_raw: [i16; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputRecord<'a> {
    BatteryPercent(u8),
    Imu(ImuSample),
    Thumbstick {
        x: i16,
        y: i16,
    },
    TriggerGrip {
        trigger_raw: u16,
        grip_raw: u16,
    },
    Buttons {
        raw_bits: u8,
    },
    ControllerState {
        raw_bits: u8,
    },
    TouchProximity {
        touch_mask: u16,
        proximity_mask: u16,
        raw: [u8; 4],
    },
    IndexTriggerPressure {
        raw_12bit: u16,
    },
    IndexCurl {
        curl_1d: u8,
        index_slider: u8,
        joint_angles_s12: [i16; 4],
    },
    Opaque {
        notification_id: u8,
        bytes: &'a [u8],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputRecordError {
    WrongLength {
        notification_id: u8,
        expected: usize,
        actual: usize,
    },
}

fn require_len(id: u8, bytes: &[u8], expected: usize) -> Result<(), InputRecordError> {
    if bytes.len() == expected {
        Ok(())
    } else {
        Err(InputRecordError::WrongLength {
            notification_id: id,
            expected,
            actual: bytes.len(),
        })
    }
}

/// Decode only notification fields that TouchFrame's source labels as known.
/// Undecoded IDs (including sensor bytes with unknown semantics) are opaque.
pub fn decode_input_record(id: u8, bytes: &[u8]) -> Result<InputRecord<'_>, InputRecordError> {
    match id {
        0 => {
            require_len(id, bytes, 1)?;
            Ok(InputRecord::BatteryPercent(bytes[0]))
        }
        1 => {
            require_len(id, bytes, 18)?;
            Ok(InputRecord::Imu(ImuSample {
                timestamp_us: read_u48(&bytes[..6]),
                accel_raw: [read_i16(bytes, 6), read_i16(bytes, 8), read_i16(bytes, 10)],
                gyro_raw: [
                    read_i16(bytes, 12),
                    read_i16(bytes, 14),
                    read_i16(bytes, 16),
                ],
            }))
        }
        2 => {
            require_len(id, bytes, 4)?;
            Ok(InputRecord::Thumbstick {
                x: read_i16(bytes, 0),
                y: read_i16(bytes, 2),
            })
        }
        3 => {
            require_len(id, bytes, 3)?;
            let packed = bytes[0] as u32 | ((bytes[1] as u32) << 8) | ((bytes[2] as u32) << 16);
            Ok(InputRecord::TriggerGrip {
                trigger_raw: (packed & 0x0FFF) as u16,
                grip_raw: ((packed >> 12) & 0x0FFF) as u16,
            })
        }
        4 => {
            require_len(id, bytes, 1)?;
            Ok(InputRecord::Buttons { raw_bits: bytes[0] })
        }
        6 => {
            require_len(id, bytes, 1)?;
            Ok(InputRecord::ControllerState { raw_bits: bytes[0] })
        }
        9 => {
            require_len(id, bytes, 4)?;
            let b = bytes[0];
            let c = bytes[1];
            let touch = (b & 1) as u16
                | ((((b >> 2) & 1) as u16) << 1)
                | ((((b >> 4) & 1) as u16) << 2)
                | ((((c >> 2) & 1) as u16) << 3)
                | ((((b >> 6) & 1) as u16) << 4)
                | (((c & 1) as u16) << 10);
            let proximity = ((((b >> 1) & 1) as u16) << 5)
                | ((((b >> 3) & 1) as u16) << 6)
                | ((((b >> 5) & 1) as u16) << 7)
                | ((((b >> 7) & 1) as u16) << 8)
                | ((((c >> 3) & 1) as u16) << 9)
                | ((((c >> 1) & 1) as u16) << 11);
            Ok(InputRecord::TouchProximity {
                touch_mask: touch,
                proximity_mask: proximity,
                raw: [bytes[0], bytes[1], bytes[2], bytes[3]],
            })
        }
        0x15 => {
            require_len(id, bytes, 2)?;
            Ok(InputRecord::IndexTriggerPressure {
                raw_12bit: u16::from_le_bytes([bytes[0], bytes[1]]) & 0x0FFF,
            })
        }
        0x17 => {
            require_len(id, bytes, 8)?;
            let packed = u64::from_le_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ]);
            let mut angles = [0i16; 4];
            for (index, angle) in angles.iter_mut().enumerate() {
                let raw = ((packed >> (16 + index * 12)) & 0x0FFF) as u16;
                *angle = if raw & 0x0800 != 0 {
                    raw as i16 - 4096
                } else {
                    raw as i16
                };
            }
            Ok(InputRecord::IndexCurl {
                curl_1d: bytes[0],
                index_slider: bytes[1],
                joint_angles_s12: angles,
            })
        }
        _ => Ok(InputRecord::Opaque {
            notification_id: id,
            bytes,
        }),
    }
}

fn read_u48(bytes: &[u8]) -> u64 {
    let mut value = 0u64;
    for (index, byte) in bytes.iter().take(6).enumerate() {
        value |= (*byte as u64) << (index * 8);
    }
    value
}

fn read_i16(bytes: &[u8], offset: usize) -> i16 {
    i16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(
        notification_id: u8,
        fragment_sequence: u8,
        is_last_fragment: bool,
        is_unfragmented: bool,
        payload: &[u8],
    ) -> NotificationChunk<'_> {
        NotificationChunk {
            notification_id,
            fragment_sequence,
            is_last_fragment,
            is_unfragmented,
            payload,
        }
    }

    #[test]
    fn parses_touchplus_25_byte_request_and_retains_unknown_tail() {
        let mut bytes = [0u8; CONNECT_REQUEST_LEN];
        bytes[0] = 0;
        bytes[1] = CONNECT_REQUEST_FORMAT;
        bytes[2..10].copy_from_slice(&0x0123_4567_89AB_CDEFu64.to_le_bytes());
        bytes[10..14].copy_from_slice(&[1, 23, 1, 0x90]);
        bytes[14] = 2;
        bytes[15..23].copy_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
        bytes[23..25].copy_from_slice(&[0xA5, 0x5A]);
        let request = parse_connection_request(0x01, &bytes).unwrap();
        assert_eq!(request.device_id, 0x0123_4567_89AB_CDEF);
        assert_eq!((request.version_major, request.version_minor), (1, 23));
        assert_eq!(request.hand(), Hand::Right);
        assert_eq!(request.board_id, 0x90);
        assert_eq!(request.slots_requested, 2);
        assert!(request.requests_supported_slot_count());
        assert!(request.has_documented_version());
        assert_eq!(request.steady_state_iv, 0x1122_3344_5566_7788);
        assert_eq!(request.unknown_tail, [0xA5, 0x5A]);
    }

    #[test]
    fn connection_request_rejects_bad_prefix_length_kind_and_format() {
        let bytes = [0u8; CONNECT_REQUEST_LEN];
        assert_eq!(
            parse_connection_request(0x02, &bytes),
            Err(ParseError::WrongPrefix)
        );
        assert_eq!(
            parse_connection_request(0x01, &bytes[..24]),
            Err(ParseError::WrongLength)
        );
        let mut wrong_kind = bytes;
        wrong_kind[1] = CONNECT_REQUEST_FORMAT;
        wrong_kind[0] = 1;
        assert_eq!(
            parse_connection_request(0x01, &wrong_kind),
            Err(ParseError::WrongMessageType)
        );
        let mut wrong_format = bytes;
        wrong_format[1] = 0x10;
        assert_eq!(
            parse_connection_request(0x01, &wrong_format),
            Err(ParseError::UnsupportedFormat)
        );
    }

    #[test]
    fn preserves_unconfirmed_hand_and_unusual_requested_slots() {
        let mut bytes = [0u8; CONNECT_REQUEST_LEN];
        bytes[1] = CONNECT_REQUEST_FORMAT;
        bytes[12] = 0xFE;
        bytes[14] = 4;
        let request = parse_connection_request(0x01, &bytes).unwrap();
        assert_eq!(request.hand(), Hand::Unconfirmed(0xFE));
        assert!(!request.requests_supported_slot_count());
    }

    #[test]
    fn parses_notification_uplink_and_single_chunk() {
        let chunk_header = (0x8000u16 | (4 << 5) | 2).to_le_bytes();
        let plaintext = [
            1,
            0,
            0x4A,
            chunk_header[0],
            chunk_header[1],
            0xDE,
            0xAD,
            0xBE,
            0xEF,
        ];
        let uplink = parse_controller_uplink(0x02, &plaintext).unwrap();
        assert_eq!(uplink.slot, 1);
        assert!(uplink.is_notification());
        assert_eq!(uplink.sequence(), 10);
        let chunk = uplink
            .notification_chunks()
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(chunk.notification_id, 2);
        assert_eq!(chunk.fragment_sequence, 0);
        assert!(chunk.is_last_fragment && chunk.is_unfragmented);
        assert_eq!(chunk.payload, &[0xDE, 0xAD, 0xBE, 0xEF]);
    }

    #[test]
    fn uplink_parser_rejects_wrong_prefix_short_body_and_slot_mismatch() {
        assert_eq!(
            parse_controller_uplink(0x01, &[1, 0, 0]),
            Err(ParseError::WrongPrefix)
        );
        assert_eq!(
            parse_controller_uplink(0x02, &[1, 0]),
            Err(ParseError::TruncatedTransportHeader)
        );
        assert_eq!(
            parse_controller_uplink(0x02, &[2, 0, 0]),
            Err(ParseError::SlotOutOfRange)
        );
    }

    #[test]
    fn chunk_iterator_rejects_truncated_header_and_payload() {
        assert_eq!(
            NotificationChunkIter::new(&[0]).next(),
            Some(Err(ChunkError::TruncatedHeader))
        );
        let mut iter = NotificationChunkIter::new(&[0x82, 0x80, 0xAA]);
        assert_eq!(iter.next(), Some(Err(ChunkError::TruncatedPayload)));
        assert!(iter.next().is_none());
    }

    #[test]
    fn reassembles_single_chunk_notification() {
        let mut reassembler = NotificationReassembler::new();
        assert_eq!(
            reassembler.push(chunk(2, 0, true, true, &[0xAA, 0xBB])),
            Ok(ReassemblyEvent::Complete {
                notification_id: 2,
                payload: &[0xAA, 0xBB],
            })
        );
        assert_eq!(
            reassembler.push(chunk(3, 0, true, true, &[0xCC])),
            Ok(ReassemblyEvent::Complete {
                notification_id: 3,
                payload: &[0xCC],
            })
        );
        assert!(!reassembler.is_pending());
    }

    #[test]
    fn reassembles_fragments_across_controller_notifications() {
        let mut reassembler = NotificationReassembler::new();
        assert_eq!(
            reassembler.push(chunk(0x17, 0, false, false, &[0x10, 0x11])),
            Ok(ReassemblyEvent::Pending)
        );
        assert_eq!(
            reassembler.push(chunk(0x17, 1, false, false, &[0x20, 0x21])),
            Ok(ReassemblyEvent::Pending)
        );

        let completed = reassembler
            .push(chunk(0x17, 2, true, false, &[0x30]))
            .unwrap();
        assert_eq!(
            completed,
            ReassemblyEvent::Complete {
                notification_id: 0x17,
                payload: &[0x10, 0x11, 0x20, 0x21, 0x30],
            }
        );
        assert!(!reassembler.is_pending());
    }

    #[test]
    fn reassembles_wire_encoded_chunks_across_controller_packets() {
        let first_packet = [0x77, 0x00, 0xAA, 0xBB, 0xCC];
        let second_packet = [0x57, 0x90, 0xDD, 0xEE];
        let mut reassembler = NotificationReassembler::new();

        let mut first_chunks = NotificationChunkIter::new(&first_packet);
        let first = first_chunks.next().unwrap().unwrap();
        assert!(first_chunks.next().is_none());
        assert_eq!(
            reassembler.push(first),
            Ok(ReassemblyEvent::Pending)
        );

        let mut second_chunks = NotificationChunkIter::new(&second_packet);
        let second = second_chunks.next().unwrap().unwrap();
        assert!(second_chunks.next().is_none());
        assert_eq!(
            reassembler.push(second),
            Ok(ReassemblyEvent::Complete {
                notification_id: 0x17,
                payload: &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE],
            })
        );
    }

    #[test]
    fn fragment_reassembler_rejects_unexpected_and_missing_sequences() {
        let mut reassembler = NotificationReassembler::new();
        assert_eq!(
            reassembler.push(chunk(4, 2, true, false, &[1])),
            Err(ReassemblyError::UnexpectedFragmentStart { actual_sequence: 2 })
        );

        assert_eq!(
            reassembler.push(chunk(4, 0, false, false, &[1])),
            Ok(ReassemblyEvent::Pending)
        );
        assert_eq!(
            reassembler.push(chunk(4, 2, true, false, &[2])),
            Err(ReassemblyError::FragmentSequenceMismatch {
                expected: 1,
                actual: 2
            })
        );
        assert!(!reassembler.is_pending());
    }

    #[test]
    fn fragment_reassembler_rejects_notification_id_changes() {
        let mut reassembler = NotificationReassembler::new();
        assert_eq!(
            reassembler.push(chunk(3, 0, false, false, &[1, 2])),
            Ok(ReassemblyEvent::Pending)
        );
        assert_eq!(
            reassembler.push(chunk(4, 1, true, false, &[3])),
            Err(ReassemblyError::NotificationIdMismatch {
                expected: 3,
                actual: 4
            })
        );
        assert!(!reassembler.is_pending());
    }

    #[test]
    fn fragment_reassembler_enforces_63_byte_aggregate_limit() {
        let mut reassembler = NotificationReassembler::new();
        let first = [0x11; 40];
        let second = [0x22; 24];
        assert_eq!(
            reassembler.push(chunk(8, 0, false, false, &first)),
            Ok(ReassemblyEvent::Pending)
        );
        assert_eq!(
            reassembler.push(chunk(8, 1, true, false, &second)),
            Err(ReassemblyError::AggregatePayloadTooLong {
                current_len: 40,
                fragment_len: 24,
                maximum: MAX_REASSEMBLED_NOTIFICATION_LEN,
            })
        );
        assert!(!reassembler.is_pending());
    }

    #[test]
    fn fragment_reassembler_discards_interrupted_and_exhausted_chains() {
        let mut reassembler = NotificationReassembler::new();
        assert_eq!(
            reassembler.push(chunk(5, 0, false, false, &[1])),
            Ok(ReassemblyEvent::Pending)
        );
        assert_eq!(
            reassembler.push(chunk(6, 0, true, true, &[9])),
            Err(ReassemblyError::InterruptedByUnfragmentedChunk { notification_id: 6 })
        );
        assert!(!reassembler.is_pending());

        for sequence in 0..7 {
            assert_eq!(
                reassembler.push(chunk(5, sequence, false, false, &[sequence])),
                Ok(ReassemblyEvent::Pending)
            );
        }
        assert_eq!(
            reassembler.push(chunk(5, 7, false, false, &[7])),
            Err(ReassemblyError::FragmentSequenceExhausted)
        );
        assert!(!reassembler.is_pending());
    }

    #[test]
    fn decodes_known_input_records_and_leaves_unknown_records_opaque() {
        assert_eq!(
            decode_input_record(0, &[87]).unwrap(),
            InputRecord::BatteryPercent(87)
        );
        assert_eq!(
            decode_input_record(2, &[0x00, 0x80, 0xFF, 0x7F]).unwrap(),
            InputRecord::Thumbstick {
                x: i16::MIN,
                y: i16::MAX
            }
        );
        let packed = 0xABC123u32;
        assert_eq!(
            decode_input_record(
                3,
                &[packed as u8, (packed >> 8) as u8, (packed >> 16) as u8]
            )
            .unwrap(),
            InputRecord::TriggerGrip {
                trigger_raw: 0x123,
                grip_raw: 0xABC
            }
        );
        assert_eq!(
            decode_input_record(4, &[0x0F]).unwrap(),
            InputRecord::Buttons { raw_bits: 0x0F }
        );
        assert_eq!(
            decode_input_record(0x20, &[1, 2, 3, 4, 5, 6]).unwrap(),
            InputRecord::Opaque {
                notification_id: 0x20,
                bytes: &[1, 2, 3, 4, 5, 6]
            }
        );
    }

    #[test]
    fn decodes_imu_sample_timestamp_and_raw_axes() {
        let mut bytes = [0u8; 18];
        bytes[..6].copy_from_slice(&0x0102_0304_0506u64.to_le_bytes()[..6]);
        bytes[6..12].copy_from_slice(&[0x00, 0x04, 0x00, 0xF8, 0xFF, 0x7F]);
        bytes[12..18].copy_from_slice(&[0x00, 0x02, 0x00, 0xFE, 0xFF, 0x7F]);
        let InputRecord::Imu(sample) = decode_input_record(1, &bytes).unwrap() else {
            panic!("expected IMU notification");
        };
        assert_eq!(sample.timestamp_us, 0x0102_0304_0506);
        assert_eq!(sample.accel_raw, [1024, -2048, 32767]);
        assert_eq!(sample.gyro_raw, [512, -512, 32767]);
    }

    #[test]
    fn decodes_touch_proximity_and_trigger_pressure_without_reinterpreting_unknown_bytes() {
        let record = decode_input_record(9, &[0b0101_0101, 0b0000_1101, 0xAA, 0x55]).unwrap();
        let InputRecord::TouchProximity {
            touch_mask,
            proximity_mask,
            raw,
        } = record
        else {
            panic!("expected touch/proximity");
        };
        assert_eq!(raw, [0b0101_0101, 0b0000_1101, 0xAA, 0x55]);
        assert_ne!(touch_mask, 0);
        assert_ne!(proximity_mask, 0);
        assert_eq!(
            decode_input_record(0x15, &[0xFF, 0x0F]).unwrap(),
            InputRecord::IndexTriggerPressure { raw_12bit: 0x0FFF }
        );
    }

    #[test]
    fn decodes_index_curl_signed_12_bit_angles() {
        let mut packed = 0u64;
        let expected = [100i16, -100, 2047, -2048];
        for (index, angle) in expected.iter().enumerate() {
            packed |= ((*angle as u16 as u64) & 0x0FFF) << (16 + index * 12);
        }
        let mut bytes = packed.to_le_bytes();
        bytes[0] = 200;
        bytes[1] = 150;
        assert_eq!(
            decode_input_record(0x17, &bytes).unwrap(),
            InputRecord::IndexCurl {
                curl_1d: 200,
                index_slider: 150,
                joint_angles_s12: expected
            }
        );
    }

    #[test]
    fn known_record_length_errors_are_reported() {
        assert_eq!(
            decode_input_record(1, &[0; 17]),
            Err(InputRecordError::WrongLength {
                notification_id: 1,
                expected: 18,
                actual: 17
            })
        );
    }
}
