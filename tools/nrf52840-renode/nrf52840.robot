*** Settings ***
Suite Setup                   Renode Suite Setup
Suite Teardown                Renode Suite Teardown
Test Setup                    Reset Emulation
Test Teardown                 Renode Test Teardown
Resource                      ${RENODEKEYWORDS}

*** Variables ***
${SCRIPT}                    ${CURDIR}/nrf52840.resc
${UART}                      sysbus.uart0
${BOOT_LINE}                 Renode nRF52840 peripheral smoke booted
${ECB_LINE}                  PASS: ECB AES-128 known-answer test
${PPI_LINE}                  PASS: TIMER0 COMPARE0 -> PPI CH0 -> RADIO READY
${RADIO_LINE}                PASS: RADIO DISABLE event
${DONE_LINE}                 PASS: all nRF52840 peripheral smoke checks

*** Keywords ***
Prepare Firmware
    Execute Command           $bin="${CURDIR}/artifacts/nrf52840-renode-smoke.elf"
    Execute Script            ${SCRIPT}
    Create Terminal Tester    ${UART}

*** Test Cases ***
Should Exercise nRF52840 Peripheral Chain
    Prepare Firmware
    Start Emulation
    Wait For Line On Uart     ${BOOT_LINE}
    Wait For Line On Uart     ${ECB_LINE}
    Wait For Line On Uart     ${PPI_LINE}
    Wait For Line On Uart     ${GPIOTE_LINE}
    Wait For Line On Uart     ${RADIO_TX_LINE}
    Wait For Line On Uart     ${RADIO_LINE}
    Wait For Line On Uart     ${DONE_LINE}
