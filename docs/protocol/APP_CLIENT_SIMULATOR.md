# APP/Pulsar client simulator design

**Profile:** Patchvara APP-link research, explicitly tested with a left Quest 2 controller on firmware v1.9.2.  
**Purpose:** host-simulated client state and timing; not a Touch Pro compatibility claim.

## Beacon

The radio driver supplies S0 and the LEN body. S0 must be 0x04. The body is 14 bytes of header plus a payload of 12–56 bytes:

| Body offset | Bytes | Field |
|---:|---:|---|
| 0 | 5 | 40-bit channel map; logical channel c is bit c+3 |
| 5 | 1 | raw hop index 0–36 |
| 6 | 2 | sync interval, little-endian u16 slots |
| 8 | 6 | host system time, little-endian u48 microseconds |
| 14 | 12–56 | non-empty payload |

The implementation rejects a payload shorter than 12 bytes because the source reports that the controller accept parser can read residual bytes when given a short beacon payload. Idle is 12 zero bytes.

## Frequency and channel map

The link has 37 logical channels:
- channel 0–10: 2404 + 2*c MHz;
- channel 11–36: 2406 + 2*c MHz.

This omits 2426 MHz, the SPL pairing channel. Channel-mask bits 0–2 are reserved and zero. At least eight channels must be enabled. At least one of 0/17/36 must be enabled in a host configuration.

The raw hop seed is (link_address[0] % 11) + 5. For delta slots, the raw index is (raw + seed*delta) % 37. Mapping to the enabled list G is applied afterward: use raw if enabled, otherwise G[raw % |G|]. The simulator reproduces the published six-slot conformance vector for address first byte 0x3d (seed 11) with channels 10–19 masked out.

A new mask announced by a beacon applies to the next slot; that beacon itself was received using the previous mask. When tracking, the client compares the radio driver's actual receive channel against the channel predicted by the previous mask and rejects a mismatch without advancing state. The client retains the previous mask if a new mask has reserved bits set or fewer than eight enabled channels.

## Seek and time synchronization

An unsynchronized client cycles seek channels 0 -> 17 -> 36, dwelling 75 ms on each. After a beacon is acquired, the receiver opens a 400 us window beginning 100 us before the expected beacon start. Every accepted beacon re-anchors the local slot grid.

The RADIO ADDRESS event timestamp is 24 us after the first preamble bit at 2 Mbit/s. All protocol times are normalized using on_air = address_event - 24 us.

The host clock in the beacon is 48-bit microseconds. The client stores an extended host value and maps its extended local timer to it using offset = host_system_time - local_on_air_time. Each accepted sample replaces the offset; there is no averaging. Samples must pass:
- local on-air time strictly increases;
- host 48-bit time advances monotonically (with modular extension across a genuine 48-bit wrap);
- abs(delta_local - delta_host) <= 50 us + delta_local*50/1,000,000.

A rejected clock sample is counted and ignored, but the beacon still updates hopping and slot timing. Host-time translation has a separate caller-configured maximum anchor age and rejects timestamps before the anchor or beyond that age. This prevents a once-valid offset from being used indefinitely after beacon loss. After more than 24 missed beacons, the client returns to seek acquisition and clears the clock mapping.

The 32-bit local microsecond timer is extended to 64 bits. Small out-of-order lookups are returned in the current epoch without moving the high-water mark. A large backwards step is treated as a wrap; a large forward step can be recognized as a late read from the previous epoch.

## Attachment

An unattached client responds in the seek slot:
- prefix 0x01;
- nominal on-air offset 350 us;
- 14-byte plaintext before CCM: 00 01, device ID (8 bytes), controller type (4 bytes).
- the documented hand identifier is byte 2 of the controller-type field (packet byte 12): 1 left, 2 right.

Accept payload is 01 00 02 + device ID (8) + endpoint (1). Only a matching ID and endpoint 1–4 attach the client. The client then answers in prefix endpoint+1 at offsets 575/875/1175/1475 us. A repeated accept is ignored once attached so an already-joined client cannot be silently reassigned by a duplicate payload.

The implementation forms the attach request and, after authentication/decryption, classifies answer plaintext into attach request, notification or command reply. Notification classification preserves the seven-byte header and remaining record bytes without interpreting them. The same article identifies the detailed button/stick/touch/IMU record layout as a separate data-format topic, so no record tags, scales or field offsets are guessed here.

## Decrypted answer classification

After CCM authentication succeeds, `parse_decrypted_answer(prefix, plaintext)` classifies the outer payload using the documented rules:

- Prefix `0x01`: 14-byte `00 01` attach request, device ID and controller type.
- Prefixes `0x02`–`0x05`: endpoint 1–4 must match the prefix.
- Endpoint answer with bit 6 set in plaintext byte 2: notification, requiring the published seven-byte header; the parser returns the header and opaque trailing record bytes.
- Endpoint answer with bit 6 clear in plaintext byte 2: command reply, returned as endpoint, command, raw TL status and data.

The notification record structure is not decoded here. The APP-link article explicitly points to a separate data-format write-up for the button/stick/touch/IMU records; until that source or reproducible packet captures are archived, their tags, widths, scales and offsets remain unknown.

## TX deadlines

For a chosen on-air deadline:
- TXEN compare = on_air_deadline - calibrated_txen_to_on_air;
- the compare must be armed at least programming_guard_us before that compare;
- if it is already too late, skip the answer rather than transmitting late.

The research baseline uses 40 us TXEN-to-air ramp and 20 us programming guard. These are configurable placeholders, not a board measurement. Actual TXEN-to-preamble delay must be measured with the chosen board, radio mode, and driver.

## CCM

Protocol parameters:
- AES-128-CCM;
- 13-byte nonce = five zero bytes + IV;
- IV = little-endian 48-bit beacon_system_time + n*2000 + little-endian sync interval;
- AAD = one byte S0 & 0xE3;
- four-byte MIC;
- nonce length 13 implies CCM L=2 (two-byte message-length field).

The implementation uses RustCrypto CCM for host and no_std testing. It checks the generic CCM primitive with RFC 3610 Packet Vector #1 (8-byte tag), then checks APP's 4-byte tag configuration by round trip and tamper rejection. For the beacon S0 value 0x04, the associated-data byte is 0x00 after applying the S0 & 0xE3 mask. Patchvara's article does not publish an APP-specific known-answer ciphertext/MIC vector, so no protocol-specific known-answer claim is made. The eventual nRF hardware-ECB/software-CCM and nRF CCM peripheral paths must be cross-checked against this implementation before hardware use.

## Explicit non-claims

The crate is not a complete APP stack, does not implement SPL/X25519 pairing, and does not prove Quest 3 Touch Plus or Touch Pro compatibility. It contains no radio register driver and has not been hardware timed.
