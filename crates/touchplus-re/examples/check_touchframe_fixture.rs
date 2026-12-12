use std::io::{self, Read};

use quest_touchplus_re::{
    decode_input_record, parse_connection_request, parse_controller_uplink, Hand, InputRecord,
    NotificationReassembler, ReassemblyEvent, CONNECT_REQUEST_LEN,
};

fn read_u16_le(bytes: &[u8]) -> usize {
    usize::from(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn main() {
    let mut input = Vec::new();
    io::stdin()
        .read_to_end(&mut input)
        .expect("read TFX1 fixture");
    assert!(input.len() >= 4);
    assert_eq!(&input[..4], b"TFX1");

    let mut offset = 4;
    let mut saw_request = false;
    let mut saw_notification = false;
    while offset < input.len() {
        assert!(input.len() - offset >= 4, "truncated TFX1 record header");
        let kind = input[offset];
        let prefix = input[offset + 1];
        let length = read_u16_le(&input[offset + 2..offset + 4]);
        offset += 4;
        assert!(length <= input.len() - offset, "truncated TFX1 payload");
        let payload = &input[offset..offset + length];
        offset += length;

        match kind {
            1 => {
                assert!(!saw_request);
                assert_eq!(prefix, 0x01);
                assert_eq!(length, CONNECT_REQUEST_LEN);
                let request = parse_connection_request(prefix, payload).expect("request parser");
                assert_eq!(request.device_id, 0x1122_3344_5566_7788);
                assert_eq!((request.version_major, request.version_minor), (1, 23));
                assert_eq!(request.hand(), Hand::Left);
                assert_eq!(request.board_id, 0);
                assert_eq!(request.slots_requested, 1);
                assert_eq!(request.steady_state_iv, 0x1122_3344_5566_7788);
                assert_eq!(request.unknown_tail, [0, 0]);
                assert!(request.has_documented_version());
                saw_request = true;
            }
            2 => {
                assert!(!saw_notification);
                assert_eq!(prefix, 0x02);
                let uplink = parse_controller_uplink(prefix, payload).expect("uplink parser");
                assert_eq!(uplink.slot, 1);
                assert_eq!(uplink.register, 0);
                assert!(uplink.is_notification());

                let mut reassembler = NotificationReassembler::new();
                let mut seen = 0u32;
                for item in uplink.notification_chunks().expect("notification envelope") {
                    let chunk = item.expect("notification chunk");
                    match reassembler.push(chunk).expect("notification reassembly") {
                        ReassemblyEvent::Pending => {
                            panic!("unexpected fragmented record in the fixture")
                        }
                        ReassemblyEvent::Complete {
                            notification_id,
                            payload,
                        } => {
                            seen |= 1u32 << u32::from(notification_id);
                            match decode_input_record(notification_id, payload)
                                .expect("record decoder")
                            {
                                InputRecord::BatteryPercent(value) => assert_eq!(value, 87),
                                InputRecord::Imu(sample) => {
                                    assert_eq!(sample.timestamp_us, 8_000_000);
                                    assert_eq!(sample.accel_raw, [0, 0, 1024]);
                                    assert_eq!(sample.gyro_raw, [-2000, 0, 0]);
                                }
                                InputRecord::Thumbstick { x, y } => assert_eq!((x, y), (-2000, 0)),
                                InputRecord::TriggerGrip {
                                    trigger_raw,
                                    grip_raw,
                                } => {
                                    assert_eq!((trigger_raw, grip_raw), (0, 4000));
                                }
                                InputRecord::Buttons { raw_bits } => assert_eq!(raw_bits, 0),
                                InputRecord::ControllerState { .. } => {
                                    panic!("unexpected controller-state record")
                                }
                                InputRecord::TouchProximity {
                                    touch_mask,
                                    proximity_mask,
                                    raw,
                                } => {
                                    assert_eq!(touch_mask, 1);
                                    assert_eq!(proximity_mask, 0);
                                    assert_eq!(raw, [1, 0, 0, 0]);
                                }
                                InputRecord::IndexTriggerPressure { raw_12bit } => {
                                    assert_eq!(raw_12bit, 0x0ABC);
                                }
                                InputRecord::IndexCurl { .. } => {
                                    panic!("unexpected index-curl record")
                                }
                                InputRecord::Opaque {
                                    notification_id, ..
                                } => {
                                    panic!("unexpected opaque notification {notification_id:#x}");
                                }
                            }
                        }
                    }
                }
                let expected = (1u32 << 0)
                    | (1u32 << 1)
                    | (1u32 << 2)
                    | (1u32 << 3)
                    | (1u32 << 4)
                    | (1u32 << 9)
                    | (1u32 << 0x15);
                assert_eq!(seen, expected, "missing or unexpected notification IDs");
                saw_notification = true;
            }
            other => panic!("unexpected TFX1 record kind {other}"),
        }
    }

    assert!(saw_request, "missing Touch Plus request");
    assert!(saw_notification, "missing connected notification uplink");
    println!("TouchFrame C real-format packets conform to the Rust Touch Plus parser");
}
