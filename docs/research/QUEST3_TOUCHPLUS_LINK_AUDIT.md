# Quest 3 Touch Plus connected-link audit

**Review date:** 2026-12-11  
**Evidence class:** pinned upstream static reverse engineering (static-RE), not an official Meta specification and not an over-air capture.  
**Source snapshot:** [MrCheese5/TouchFrame at `74ae0a699965295a876d39ba84f56b760396f476`](https://github.com/MrCheese5/TouchFrame/commit/74ae0a699965295a876d39ba84f56b760396f476), archived with the original MIT licence and source blob IDs in [`archives/touchframe-74ae0a6/`](archives/touchframe-74ae0a6/).

This note consolidates the connection, beacon, TL, pairing and CCM findings needed before implementing a Touch Plus host. Field offsets marked confirmed below come from the archived TouchFrame protocol and RE review notes. They have not been independently validated against a live controller session. The archived source documents are the evidence; this summary does not supersede them.

## 1. Radio and host-beacon payload

The documented connected link uses Nordic proprietary 2 Mbit/s radio mode. The host sends a broadcast beacon on prefix `0xF0`, S0 `0x04`. The known logical payload offsets are:

| Offset | Meaning | Evidence / caveat |
|---:|---|---|
| 0 | Bit 0 reserved/unknown; bits 1–2: number of beacon periods until next DM beacon; bits 3–7: channel-map bits 0–4 | Byte 0 bit 0 remains unknown. |
| 1–4 | Channel-map bits 5–36, least-significant bit first | Static-RE documented. |
| 5 | Current unmapped channel index, 0–36 | Static-RE documented. |
| 6–7 | 16-bit session nonce, little-endian | Used only for the connected-link negotiation nonce. |
| 8–13 | 48-bit host-clock timestamp in microseconds, little-endian | Timestamp is the start of the beacon period used for negotiation nonce derivation. |
| 14 | Addressed-slot mask: `1 << S` for slot S, or zero | S is 1–4; slot zero is negotiation-only. |
| 15 | Acknowledgement mask, bit S for each slot heard since the previous beacon | Cleared after advertising it. |
| 16 onward | Plaintext TL packet or one accept packet | Delivered when the addressed slot bit is set, or when byte 14 is zero. |

**Beacon LENGTH is still unresolved. Do not implement the beacon packet serializer/parser yet.** The source gives LENGTH 14–50, but the reports disagree on how the CL length, the 34-byte normal-beacon host payload limit, the 36-byte negotiation beacon and the TL payload maximum of 32 bytes fit together. The static notes explicitly leave this accounting as an open hardware-day item. The byte offsets above are not enough to infer the exact transmitted LENGTH value or maximum downlink slice.

The host's CL and the TL layer are separate framing layers. Do not add or subtract the radio LENGTH byte, S0 byte, slot prefix or TL header by assumption; settle this with an independently recorded packet and CRC-valid capture.

## 2. TL packet fields

The pinned RE review marks the connected-link TL header as confirmed on both sides:

- Downlink: beacon payload offset 16 begins a plaintext TL packet `[register][flags][payload]`; documented TL payload maximum is 32 bytes.
- Uplink: after CCM decryption, plaintext begins `[slot][register][flags][data]`.
- Flags bits 0–3 are the 4-bit transaction sequence; bit 4 is read (1) versus write (0); bit 5 is the response error flag; bit 6 identifies a notification; bit 7 is unused.
- Notification TL messages use register 0 and carry the notification chunk stream parsed by `quest-touchplus-re`.

The new `NotificationReassembler` handles the notification chunk fragmentation rule separately from the TL envelope. Keep its state per controller slot. A `Pending` result means the current controller uplink's chunk iteration must stop; continue with the next uplink from that slot. It is not a TL framing or radio decoder.

## 3. Connected-link CCM and nonce regimes

The connected link does **not** use the same encryption direction as an ordinary bidirectional encrypted transport:

- Controller-to-host uplinks are AES-128-CCM protected. The host decrypts them.
- Host beacons and downlink TL data are plaintext; the host does not CCM-encrypt connected-link beacons/downlink.
- The documented CCM MIC is 4 bytes. The source records AAD as `S0 & 0xE3` (zero for S0 `0x04`) and the uplink direction bit as zero.
- The nonce is a 5-byte little-endian packet counter followed by an 8-byte IV. The packet counter is 39 bits; the direction occupies nonce bit 39.

Two distinct uplink nonce regimes are described:

| Regime | IV | Counter | Status |
|---|---|---:|---|
| Negotiation / legacy | `session_nonce << 48 \| beacon_timestamp_48`, serialized as the 48-bit beacon timestamp followed by 16-bit session nonce in little-endian nonce byte order | 0 | Static-RE derivation confirmed in the archived audit; timestamp is the start of the beacon period. |
| Steady state | The 8-byte IV supplied by the controller in connection-request bytes 15–22 | Reset at accept, then incremented once per beacon period, including skipped periods | IV source and per-period counter update are source-confirmed; the exact period that counts as counter zero needs one live MIC check. |

The pairing-wrap IV is a separate value and must not be conflated with either connected-link regime. Do not port the Quest 2 APP nonce builder into this profile.

The next cryptographic implementation gate is a repeatable recorded Touch Plus session: use a known connection request, beacon timestamps, controller uplink ciphertext and MIC to validate the direction bit, nonce byte order and first steady-state counter boundary. Do not widen a guessed counter search into a compatibility claim.

## 4. Connection request and accept

The controller request is already parsed by `quest-touchplus-re` as the distinct 25-byte message on radio prefix `0x01`. Relevant fields are:

- Bytes 0–14: request type/format, device ID, Pulsar version, handedness, board ID and requested slot count.
- Bytes 15–22: the controller-generated steady-state IV; the source says it is refreshed when entering the idle/connection state.
- Bytes 23–24: unknown and preserved verbatim.

The documented host sends one 26-byte accept body in the beacon downlink area. The controller reads bytes 0–13. Confirmed fields include:

| Accept byte(s) | Meaning |
|---:|---|
| 0 | Message type 1 |
| 1 | Host byte copied from host state; not read by the controller |
| 2 | `(format << 3) \| 2` for accept; low three bits 3 are reject |
| 3–10 | Device ID, little-endian; must match the request |
| 11 | Assigned endpoint/slot S in the range 1–4; zero is a fatal assertion |
| 12 | Flag selecting the request's nonzero steady IV; zero causes the controller to zero its IV |
| 13 | Slot count, documented value 1 |

Send only one accept. The older “second lock packet” model is explicitly corrected by the archived review: endpoint value 3 is reject, not a lock/confirmation message. The accept has no version field.

## 5. DM pairing sequence (separate from connected-link negotiation)

The source-backed SPL command byte is `(command_number << 1) | read_bit`. The reply is `[length][status][sequence][data...]`; match the response sequence, not the stale bits 1–6 in the status byte.

The audited host flow is:

1. Start request sequence at 1. Sequence 0 is treated as the initial previous sequence/retransmit.
2. Send SetupX25519Keys read command number `0x12` (on-air command byte `0x25`) with the 32-byte host public key. The controller returns its public key.
3. Send PairingData write command number `0x11` (on-air `0x22`) with the pairing-wrapped data.
4. On success, send Reset write command number `0x15` (on-air `0x2A`) with no payload, then stop DM polling and begin host beaconing after the documented transition delay.
5. If PairingData fails, the controller clears key material and moves to a failed state; regenerate SetupX25519Keys before retrying PairingData. Do not repeat a failed PairingData using the same key-exchange state.

The pairing wrap uses the X25519 shared secret, a separate random eight-byte IV sent in clear, and CCM around the wrapped payload. This pairing crypt is not the beacon-timestamp-derived connection-negotiation nonce.

The initial DM link-opening cadence and some RF scheduling details are marked inferred by the upstream notes. No pairing or state-changing command has been added to this repository's parser.

## 6. Remaining blockers before implementation or compatibility claims

| Question | Current state | Required evidence |
|---|---|---|
| Beacon LENGTH / CL length accounting | **Unknown / conflicting source notes** | Raw connected-link beacon capture with exact S0, LENGTH, payload and CRC fields; verify normal and negotiation beacons. |
| First steady-state counter period | **Unknown at one-period boundary** | Uplink CCM MIC validation using a repeatable capture around the accept and first beacon periods. |
| Pairing DM exchange and actual key agreement | Static-RE documented; no local pairing implementation | Capture from an owned test controller, then independently verify X25519 and pairing-wrap CCM vectors. |
| Radio CRC trailer byte order and timing | Some details inferred / open in the source | CRC-valid raw capture and logic-analyzer/RF timing measurement. |
| Real notification fragmentation behavior | Parser/reassembler host-tested from static-RE only | Capture a notification split over multiple controller uplinks, preserving packet boundaries and slot identity. |
| Touch Pro / Starlet | Separate, unimplemented protocol family | Independent source evidence and captures; Touch Plus results do not transfer. |

Until these gates are satisfied, the project can claim a static-RE-derived parser and host-side tests only—not a paired controller, verified cryptographic session, working radio host, or Quest 3 / Touch Pro compatibility.

## Source trail

- [Archived TouchFrame protocol summary](archives/touchframe-74ae0a6/docs/PROTOCOL.md): beacon layout, request/accept, DM pairing, TL, CCM and nonce regimes.
- [Archived RE review](archives/touchframe-74ae0a6/docs/re/REVIEW-RE.md): corrections R0–R17, especially TL, accept, SPL sequence, counter period, direction bit and cross-notification fragments.
- [Archived connected-link audit](archives/touchframe-74ae0a6/docs/re/AUDIT.md): separation of pairing wrap from connected-link negotiation nonce.
- [Archived host-link RE](archives/touchframe-74ae0a6/docs/re/LINK.md): TL and host register implementation notes.
