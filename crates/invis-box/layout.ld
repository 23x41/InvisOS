/* The whole program lies where the BIOS puts the boot sector, so that it can be copied
   from the disk as it is. */
ENTRY(boot_start)
SECTIONS
{
    . = 0x7c00;
    .boot : { KEEP(*(.boot)) }
    .text : { *(.text .text.*) }
    .rodata : { *(.rodata .rodata.*) }
    .data : { *(.data .data.* .got .got.*) }
    image_end = .;
    .bss : ALIGN(16) { bss_start = .; *(.bss .bss.* COMMON) . = ALIGN(8); bss_end = .; }
    ASSERT(bss_end < 0x9f000, "invis-box doesn't fit below the BIOS's own memory")
    /DISCARD/ : { *(.eh_frame*) *(.comment) *(.note*) *(.gcc_except_table*) }
}
