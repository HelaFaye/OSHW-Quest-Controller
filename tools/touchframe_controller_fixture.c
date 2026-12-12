/*
 * Deterministic TouchFrame ctrl_core real-format packet fixture.
 */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "ctrl_core.h"
#include "crypto.h"
#include "pulsar_cl.h"
#include "pulsar_ll.h"

static const uint8_t kKey[16] = {
  0x10,0x32,0x54,0x76,0x98,0xba,0xdc,0xfe,1,2,3,4,5,6,7,8
};
static const uint8_t kIv[8] = {0x88,0x77,0x66,0x55,0x44,0x33,0x22,0x11};

static uint64_t now_us(platform_t* p) { (void)p; return 1000100u; }
static void random_bytes(platform_t* p, uint8_t* out, size_t n) {
  (void)p; memset(out, 0x5A, n);
}
static bool ccm(platform_t* p, bool enc, const uint8_t key[16],
                const uint8_t nonce[13], const uint8_t* in,
                uint8_t len, uint8_t* out) {
  (void)p;
  if (enc) { pulsar_ccm_encrypt(key, nonce, 0, in, len, out); return true; }
  return pulsar_ccm_decrypt(key, nonce, 0, in, len, out);
}
static void emit(platform_t* p, uint8_t e, const void* b, size_t n,
                 const void* t, size_t tn) {
  (void)p; (void)e; (void)b; (void)n; (void)t; (void)tn;
}
static void kick(platform_t* p) { (void)p; }
static void halt(platform_t* p) { (void)p; }

static bool write_packet(bool accepted, uint8_t kind) {
  platform_t platform = {0};
  ctrl_t controller;
  radio_op_t op = {0};
  uint8_t nonce[PULSAR_NONCE_LEN], plain[255] = {0};
  const uint64_t now = UINT64_C(1000100);

  platform.now_us = now_us;
  platform.random = random_bytes;
  platform.ccm = ccm;
  platform.emit = emit;
  platform.kick = kick;
  platform.radio_halt = halt;
  platform.device_id = UINT64_C(0x1122334455667788);

  ctrl_init(&controller, &platform);
  controller.fmt = &cl_real;
  controller.flags = LINK_FAKE_REAL_CONN | LINK_FAKE_STREAM_INPUT | LINK_FAKE_STREAM_IMU;
  controller.state = CTRL_FOLLOWING;
  controller.accepted = accepted;
  controller.paired = true;
  controller.device_id = UINT64_C(0x1122334455667788);
  controller.netaddr = UINT32_C(0x5EED1234);
  memcpy(controller.key, kKey, sizeof(kKey));
  memcpy(controller.iv, kIv, sizeof(kIv));
  controller.dir = 0;
  controller.session_nonce = UINT16_C(0xBEEF);
  controller.want_slot = 1;
  controller.slot = 1;
  controller.period = 4000;
  controller.accept_period = 3999;
  controller.beacon_ts = UINT64_C(8000000);
  controller.anchor_us = UINT64_C(1000000);
  controller.heard = true;
  controller.cur_dm = false;
  controller.last_dl_seq = 0;
  controller.tl_seq = 0;
  controller.echo_next_us = UINT64_MAX;

  if (!ctrl_next_op(&controller, now, &op) || op.kind != RADIO_OP_TX ||
      op.len < PULSAR_MIC_LEN || op.addr.tx_addr >= 8) {
    fprintf(stderr, "ctrl_next_op did not produce a valid TX operation\n");
    return false;
  }
  if (accepted) {
    pulsar_nonce_steady((uint32_t)(controller.period - controller.accept_period),
                        controller.iv, nonce);
  } else {
    pulsar_nonce_legacy(controller.session_nonce, controller.beacon_ts, nonce);
  }
  pulsar_nonce_dir(nonce, controller.dir);
  if (!pulsar_ccm_decrypt(controller.key, nonce, 0, op.payload, op.len, plain)) {
    fprintf(stderr, "TouchFrame CCM check failed for fixture kind %u\n", kind);
    return false;
  }

  const uint16_t length = (uint16_t)(op.len - PULSAR_MIC_LEN);
  const uint8_t header[4] = {
    kind, op.addr.prefix[op.addr.tx_addr],
    (uint8_t)(length & 0xFF), (uint8_t)(length >> 8)
  };
  return fwrite(header, 1, sizeof(header), stdout) == sizeof(header) &&
         fwrite(plain, 1, length, stdout) == length;
}

int main(void) {
  if (fwrite("TFX1", 1, 4, stdout) != 4) return 1;
  if (!write_packet(false, 1)) return 1;
  if (!write_packet(true, 2)) return 1;
  return fflush(stdout) == 0 ? 0 : 1;
}
