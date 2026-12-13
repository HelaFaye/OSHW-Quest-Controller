/* QEMU MPS2-AN386 memory map: 4 MiB code SRAM at 0x00000000 and
 * 4 MiB ZBT SSRAM 2&3 at 0x20000000. This is a generic Cortex-M4
 * emulation map, not the nRF52840 memory map. */
MEMORY
{
  FLASH : ORIGIN = 0x00000000, LENGTH = 4M
  RAM : ORIGIN = 0x20000000, LENGTH = 4M
}
