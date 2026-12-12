#![no_main]
#![no_std]

use core::panic::PanicInfo;
use core::ptr::{addr_of_mut, read_volatile, write_volatile};

use cortex_m_rt::entry;

const UARTE0: u32 = 0x4000_2000;
const TIMER0: u32 = 0x4000_8000;
const RADIO: u32 = 0x4000_1000;
const ECB: u32 = 0x4000_E000;
const PPI: u32 = 0x4001_F000;

const UARTE_ENABLE: u32 = UARTE0 + 0x500;
const UARTE_BAUDRATE: u32 = UARTE0 + 0x524;
const UARTE_STARTTX: u32 = UARTE0 + 0x008;
const UARTE_ENDTX: u32 = UARTE0 + 0x120;
const UARTE_TXD_PTR: u32 = UARTE0 + 0x544;
const UARTE_TXD_MAXCNT: u32 = UARTE0 + 0x548;

const ECB_TASKS_START: u32 = ECB;
const ECB_EVENTS_END: u32 = ECB + 0x100;
const ECB_ECBDATAPTR: u32 = ECB + 0x504;

const TIMER_TASKS_START: u32 = TIMER0;
const TIMER_TASKS_STOP: u32 = TIMER0 + 0x004;
const TIMER_TASKS_CLEAR: u32 = TIMER0 + 0x00C;
const TIMER_EVENTS_COMPARE0: u32 = TIMER0 + 0x140;
const TIMER_MODE: u32 = TIMER0 + 0x504;
const TIMER_BITMODE: u32 = TIMER0 + 0x508;
const TIMER_PRESCALER: u32 = TIMER0 + 0x510;
const TIMER_CC0: u32 = TIMER0 + 0x540;

const PPI_CHENSET: u32 = PPI + 0x504;
const PPI_CHENCLR: u32 = PPI + 0x508;
const PPI_CH0_EEP: u32 = PPI + 0x510;
const PPI_CH0_TEP: u32 = PPI + 0x514;

const RADIO_TASKS_DISABLE: u32 = RADIO + 0x010;
const RADIO_EVENTS_READY: u32 = RADIO + 0x100;
const RADIO_EVENTS_DISABLED: u32 = RADIO + 0x110;

const POLL_LIMIT: u32 = 2_000_000;

#[repr(C, align(4))]
struct EcbBuffer([u8; 48]);

static mut ECB_BUFFER: EcbBuffer = EcbBuffer([0; 48]);

#[entry]
fn main() -> ! {
    uart_init();
    uart_write(b"Renode nRF52840 peripheral smoke booted\r\n");

    if !test_ecb_aes128() {
        fail(b"FAIL: ECB AES-128 known-answer test\r\n");
    }
    uart_write(b"PASS: ECB AES-128 known-answer test\r\n");

    if !test_timer_ppi_radio() {
        fail(b"FAIL: TIMER0 COMPARE0 -> PPI CH0 -> RADIO READY\r\n");
    }
    uart_write(b"PASS: TIMER0 COMPARE0 -> PPI CH0 -> RADIO READY\r\n");

    if !test_radio_disable() {
        fail(b"FAIL: RADIO DISABLE event\r\n");
    }
    uart_write(b"PASS: RADIO DISABLE event\r\n");
    uart_write(b"PASS: all nRF52840 peripheral smoke checks\r\n");

    loop {
        core::hint::spin_loop();
    }
}

fn uart_init() {
    // UARTE0 uses EasyDMA in the pinned Renode nRF52840 platform.
    write_reg(UARTE_ENABLE, 8);
    write_reg(UARTE_BAUDRATE, 0x01D7_E000); // 115200 baud
}

fn uart_write(bytes: &[u8]) {
    if bytes.is_empty() || bytes.len() > 128 {
        return;
    }

    // nRF EasyDMA source buffers must reside in RAM. Copy string literals
    // from flash into this live stack buffer before starting the transfer.
    let mut tx_buffer = [0u8; 128];
    tx_buffer[..bytes.len()].copy_from_slice(bytes);

    write_reg(UARTE_ENDTX, 0);
    write_reg(UARTE_TXD_PTR, tx_buffer.as_ptr() as u32);
    write_reg(UARTE_TXD_MAXCNT, bytes.len() as u32);
    write_reg(UARTE_STARTTX, 1);

    if !wait_for_set(UARTE_ENDTX) {
        loop {
            core::hint::spin_loop();
        }
    }
}

fn test_ecb_aes128() -> bool {
    const KEY: [u8; 16] = [
        0x2B, 0x7E, 0x15, 0x16, 0x28, 0xAE, 0xD2, 0xA6,
        0xAB, 0xF7, 0x15, 0x88, 0x09, 0xCF, 0x4F, 0x3C,
    ];
    const PLAINTEXT: [u8; 16] = [
        0x6B, 0xC1, 0xBE, 0xE2, 0x2E, 0x40, 0x9F, 0x96,
        0xE9, 0x3D, 0x7E, 0x11, 0x73, 0x93, 0x17, 0x2A,
    ];
    const EXPECTED: [u8; 16] = [
        0x3A, 0xD7, 0x7B, 0xB4, 0x0D, 0x7A, 0x36, 0x60,
        0xA8, 0x9E, 0xCA, 0xF3, 0x24, 0x66, 0xEF, 0x97,
    ];

    unsafe {
        let buffer = addr_of_mut!(ECB_BUFFER) as *mut u8;
        for (index, byte) in KEY.iter().chain(PLAINTEXT.iter()).enumerate() {
            write_volatile(buffer.add(index), *byte);
        }

        write_reg(ECB_EVENTS_END, 0);
        write_reg(ECB_ECBDATAPTR, buffer as u32);
        write_reg(ECB_TASKS_START, 1);
        if !wait_for_set(ECB_EVENTS_END) {
            return false;
        }

        for (index, expected) in EXPECTED.iter().enumerate() {
            if read_volatile(buffer.add(32 + index)) != *expected {
                return false;
            }
        }
    }
    true
}

fn test_timer_ppi_radio() -> bool {
    write_reg(TIMER_TASKS_STOP, 1);
    write_reg(TIMER_EVENTS_COMPARE0, 0);
    write_reg(RADIO_EVENTS_READY, 0);

    // Route TIMER0.EVENTS_COMPARE[0] directly to RADIO.TASKS_TXEN.
    write_reg(PPI_CH0_EEP, TIMER_EVENTS_COMPARE0);
    write_reg(PPI_CH0_TEP, RADIO);
    write_reg(PPI_CHENSET, 1);

    // 16 MHz timer clock, 32-bit timer mode, prescaler 0.
    write_reg(TIMER_MODE, 0);
    write_reg(TIMER_BITMODE, 3);
    write_reg(TIMER_PRESCALER, 0);
    write_reg(TIMER_CC0, 64);
    write_reg(TIMER_TASKS_CLEAR, 1);
    write_reg(TIMER_TASKS_START, 1);

    let timer_fired = wait_for_set(TIMER_EVENTS_COMPARE0);
    let radio_ready = wait_for_set(RADIO_EVENTS_READY);

    write_reg(TIMER_TASKS_STOP, 1);
    write_reg(PPI_CHENCLR, 1);

    timer_fired && radio_ready
}

fn test_radio_disable() -> bool {
    write_reg(RADIO_EVENTS_DISABLED, 0);
    write_reg(RADIO_TASKS_DISABLE, 1);
    wait_for_set(RADIO_EVENTS_DISABLED)
}

fn wait_for_set(register: u32) -> bool {
    let mut remaining = POLL_LIMIT;
    while remaining > 0 {
        if read_reg(register) != 0 {
            return true;
        }
        remaining -= 1;
        core::hint::spin_loop();
    }
    false
}

fn fail(message: &[u8]) -> ! {
    uart_write(message);
    loop {
        core::hint::spin_loop();
    }
}

fn read_reg(address: u32) -> u32 {
    unsafe { read_volatile(address as *const u32) }
}

fn write_reg(address: u32, value: u32) {
    unsafe { write_volatile(address as *mut u32, value) }
}

#[panic_handler]
fn panic(_info: &PanicInfo<'_>) -> ! {
    uart_write(b"FAIL: panic in nRF52840 peripheral smoke\r\n");
    loop {
        core::hint::spin_loop();
    }
}
