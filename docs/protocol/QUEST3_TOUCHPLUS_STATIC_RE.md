# Quest 3 Touch Plus static-RE parser boundary

**Source:** TouchFrame, pinned at `74ae0a699965295a876d39ba84f56b760396f476`; original documents are archived under `docs/research/archives/touchframe-74ae0a6/`.  
**Implementation:** `quest-touchplus-re`.  
**Evidence class:** static reverse-engineering notes; parser tests use synthetic fixtures, not captured over-air packets.

## Connection request

The TouchFrame protocol notes describe the controller's connected-link request on radio prefix `0x01`, S0 `0x04`, with payload length `0x19` (25 bytes):

| Byte(s) | Field | Parser behavior |
|---:|---|---|
| 0 | Request type, 0 | validated |
| 1 | Format byte, `0x11` (format 2) | validated exactly |
| 2–9 | 64-bit device ID, little-endian | decoded as u64 |
| 10–11 | Pulsar version, `01 17` | decoded raw; helper reports whether it matches the documented version |
| 12 | Hand/UICR value | 0 left, 1 right, other values retained as unconfirmed |
| 13 | Board ID | retained raw |
| 14 | Requested slot count | retained raw; source says host honours 1 or 2 |
| 15–22 | Steady-state IV, u64 little-endian | decoded |
| 23–24 | Unknown | preserved verbatim |

This is not the 14-byte Quest 2 request implemented in `quest-app-link`. The two types stay separate.

## Connected controller uplink envelope

After authentication/decryption (not implemented in this crate), a connected controller packet has radio prefix `S + 1` for endpoint slot `S = 1..4`. The plaintext starts with:

`[slot S][TL register][TL flags][TL payload...]`

The parser checks that prefix and slot agree. For TL packets it retains the register, flags and payload. It identifies notification TL messages when register is 0 and flags bit 6 is set. TL flag accessors expose sequence bits 0–3, read bit 4 and error bit 5.

## Notification chunks

Notification payload begins with a stream of repeated chunks. Each chunk has a little-endian u16 header:

| Bits | Meaning |
|---:|---|
| 0–4 and 11 | notification ID: `(header & 0x1f) | ((header >> 6) & 0x20)` |
| 5–10 | payload length (0–63 bytes) |
| 12–14 | fragment sequence |
| 15 | last-fragment flag |

The parser provides an iterator over individual chunks and a separate `NotificationReassembler` state machine. The reassembler is allocation-free, uses a fixed 63-byte buffer, and must be instantiated per controller slot. It accepts either an unfragmented chunk or a sequence beginning at fragment 0; subsequent fragments must keep the same notification ID and increment the 3-bit sequence by one. The aggregate payload may not exceed 63 bytes. A sequence gap, ID change, interrupted chain, excess length or unfinished sequence at fragment 7 clears the in-progress data and returns an error. On `Pending`, the caller must stop parsing the current controller uplink and resume reassembly on the next uplink from that same slot. After an error, the caller must discard the remaining chunks in that controller notification and wait for a fresh fragment-0 start. Completion returns a borrowed slice into the reassembler buffer, valid only until its next push or reset call. These rules are derived from TouchFrame's pinned static-RE notes and remain unverified against live radio captures.

## Supported input records

Only input record sizes/fields identified by the pinned source notes are decoded:

| Notification ID | Length | Current parser output |
|---:|---:|---|
| 0 | 1 | battery percent |
| 1 | 18 | 48-bit dongle-clock timestamp, 3 raw i16 acceleration values, 3 raw i16 gyro values |
| 2 | 4 | thumbstick X/Y as i16 |
| 3 | 3 | packed 12-bit index trigger and 12-bit grip values |
| 4 | 1 | raw button bits |
| 6 | 1 | raw controller-state flags |
| 9 | 4 | documented touch/proximity bit positions plus all four raw bytes |
| 0x15 | 2 | low 12 bits of index-trigger pressure |
| 0x17 | 8 | curl, index slider and four signed 12-bit joint-angle values |
| Other IDs | variable | opaque byte slice |

The names “thumbrest” for touch/proximity bits 3/9 are inferred by the upstream notes; the “trigger2” labels for bits 10/11 remain unknown. The parser returns positional masks and the original raw four-byte record rather than assigning semantic names.

Notification IDs 0x20 and 0x21 are explicitly preserved as opaque data because their payload meaning is unknown in the source notes.

The IMU record remains in raw sensor units. The source recommends reading command register 0x32 for per-controller ranges and scale factors; a conversion path is not included in this parser yet.

## Deliberately not implemented

- Host beacon parser/builder. The source table describes map, unmapped index, session nonce, timestamp, addressed-slot mask, ack mask and downlink, but its nearby LENGTH bounds / payload accounting are not fully reconciled. Do not invent a beacon packet-length interpretation.
- SPL / X25519 pairing and key storage.
- Negotiation and steady-state CCM nonce/counter implementation.
- Downlink TL request/response host.
- RF transport and live capture/validation of the reassembly path.
- Physical radio, sniffer capture, MIC verification against a real Touch Plus.
- Touch Pro / Starlet profile.

This crate is a static-RE parser prototype, not a working Touch Plus host or compatibility claim.
