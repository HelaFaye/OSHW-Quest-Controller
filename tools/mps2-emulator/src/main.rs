#![no_main]
#![no_std]

use core::panic::PanicInfo;

use cortex_m as _;
use cortex_m_rt::entry;
use cortex_m_semihosting::{debug, hprintln};
use quest_app_link::{
    app_nonce, decrypt_answer, encrypt_answer, ChannelMap, CcmError, Timer32Extender,
    TimerExtendEvent,
};
use quest_pose_wire::{
    decode_frame, encode_frame, extrapolate_position, PoseFrame, SequenceEvent, SequenceTracker,
    StreamDecoder, FRAME_LEN, STATUS_FSYNC_LOCKED, STATUS_VIO_VALID,
};
use quest_touchplus_re::{
    decode_input_record, parse_connection_request, parse_controller_uplink, Hand, InputRecord,
    CONNECT_REQUEST_FORMAT, CONNECT_REQUEST_LEN,
};

#[entry]
fn main() -> ! {
    let _ = hprintln!("QEMU MPS2-AN386 Cortex-M4 smoke image booted");

    test_pose_wire();
    let _ = hprintln!("PASS: pose wire encode/decode, CRC, stream and sequence logic");

    test_app_link();
    let _ = hprintln!("PASS: APP channel map, timer rollover and software CCM");

    test_touchplus_parser();
    let _ = hprintln!("PASS: Touch Plus request, uplink, chunk and input parsing");

    let _ = hprintln!("PASS: all Cortex-M4 emulator checks");
    debug::exit(debug::EXIT_SUCCESS);
    loop {}
}

fn test_pose_wire() {
    let pose = PoseFrame {
        sequence: 7,
        status: STATUS_VIO_VALID | STATUS_FSYNC_LOCKED,
        timestamp_ns: 123_456_789,
        position_m: [1.25, -2.5, 3.75],
        orientation_xyzw: [0.0, 0.0, 0.0, 1.0],
        velocity_mps: [0.25, -0.5, 1.0],
    };

    let encoded = encode_frame(&pose).unwrap();
    assert_eq!(encoded.len(), FRAME_LEN);
    assert_eq!(encoded, committed_pose_vector());
    assert_eq!(decode_frame(&encoded).unwrap(), pose);

    let predicted = extrapolate_position(&pose, 1_000, 5_000).unwrap();
    assert!((predicted[0] - 1.25025).abs() < 1.0e-6);
    assert!((predicted[1] - (-2.5005)).abs() < 1.0e-6);
    assert!((predicted[2] - 3.751).abs() < 1.0e-6);

    let mut stream = StreamDecoder::new();
    let mut received = false;
    for byte in encoded {
        if let Some(frame) = stream.push(byte) {
            assert_eq!(frame, pose);
            received = true;
        }
    }
    assert!(received);
    assert_eq!(stream.accepted_frames(), 1);

    let mut sequences = SequenceTracker::new();
    assert_eq!(
        sequences.observe(254),
        SequenceEvent::First { sequence: 254 }
    );
    assert_eq!(
        sequences.observe(255),
        SequenceEvent::InOrder { sequence: 255 }
    );
    assert_eq!(
        sequences.observe(0),
        SequenceEvent::InOrder { sequence: 0 }
    );
}

fn committed_pose_vector() -> [u8; FRAME_LEN] {
    let hex = include_str!("../../../crates/pose-wire/test-vectors/pose-v1-golden.hex");
    let bytes = hex.trim().as_bytes();
    assert_eq!(bytes.len(), FRAME_LEN * 2);

    let mut frame = [0u8; FRAME_LEN];
    for (index, output) in frame.iter_mut().enumerate() {
        *output = (hex_nibble(bytes[index * 2]) << 4) | hex_nibble(bytes[index * 2 + 1]);
    }
    frame
}

fn hex_nibble(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        b'A'..=b'F' => byte - b'A' + 10,
        _ => panic!("invalid digit in committed golden vector"),
    }
}

fn test_app_link() {
    let all_channels = ((1u64 << 37) - 1) << 3;
    let channels = ChannelMap::from_raw_mask(all_channels).unwrap();
    assert_eq!(channels.len(), 37);

    let mut timer = Timer32Extender::new();
    assert_eq!(timer.extend(0xFFFF_FFF0).1, TimerExtendEvent::FirstSample);
    let (extended, event) = timer.extend(0x0000_0010);
    assert_eq!(event, TimerExtendEvent::Wrapped);
    assert_eq!(extended, 0x1_0000_0010);

    let key = [0x42; 16];
    let nonce = app_nonce(0x01_02_03_04_05_06, 3, 30);
    let plaintext = [0x01, 0x23, 0x45, 0x67, 0x89];
    let mut ciphertext = plaintext;
    let mic = encrypt_answer(&key, &nonce, 0x04, &mut ciphertext).unwrap();
    assert_ne!(ciphertext, plaintext);
    decrypt_answer(&key, &nonce, 0x04, &mut ciphertext, &mic).unwrap();
    assert_eq!(ciphertext, plaintext);

    let mut corrupted = plaintext;
    let mut bad_mic = encrypt_answer(&key, &nonce, 0x04, &mut corrupted).unwrap();
    bad_mic[0] ^= 1;
    assert_eq!(
        decrypt_answer(&key, &nonce, 0x04, &mut corrupted, &bad_mic),
        Err(CcmError::AuthenticationFailed)
    );
}

fn test_touchplus_parser() {
    let mut request_bytes = [0u8; CONNECT_REQUEST_LEN];
    request_bytes[1] = CONNECT_REQUEST_FORMAT;
    request_bytes[2..10].copy_from_slice(&0x0123_4567_89AB_CDEFu64.to_le_bytes());
    request_bytes[10..14].copy_from_slice(&[1, 23, 1, 0x90]);
    request_bytes[14] = 2;
    request_bytes[15..23].copy_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
    request_bytes[23..25].copy_from_slice(&[0xA5, 0x5A]);

    let request = parse_connection_request(0x01, &request_bytes).unwrap();
    assert_eq!(request.device_id, 0x0123_4567_89AB_CDEF);
    assert_eq!(request.hand(), Hand::Right);
    assert_eq!(request.slots_requested, 2);
    assert_eq!(request.steady_state_iv, 0x1122_3344_5566_7788);
    assert_eq!(request.unknown_tail, [0xA5, 0x5A]);

    let header = (0x8000u16 | (4 << 5) | 2).to_le_bytes();
    let uplink_bytes = [
        1, 0, 0x40, header[0], header[1], 0x00, 0x80, 0xFF, 0x7F,
    ];
    let uplink = parse_controller_uplink(0x02, &uplink_bytes).unwrap();
    assert!(uplink.is_notification());

    let chunk = uplink
        .notification_chunks()
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    assert_eq!(chunk.notification_id, 2);
    let InputRecord::Thumbstick { x, y } =
        decode_input_record(chunk.notification_id, chunk.payload).unwrap()
    else {
        panic!("expected thumbstick notification");
    };
    assert_eq!(x, i16::MIN);
    assert_eq!(y, i16::MAX);
}

#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    let _ = hprintln!("FAIL: {}", info);
    debug::exit(debug::EXIT_FAILURE);
    loop {}
}
