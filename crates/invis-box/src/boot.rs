//! From the BIOS to 64-bit mode. The BIOS loads the first sector of the disk at 0x7c00;
//! that loads the sectors behind it, which hold the rest of this program.
//!
//! Memory after that (see also main.rs):
//!
//! | From | What |
//! | --- | --- |
//! | 0x1000 | Page tables: the first 4 GiB, each address at itself |
//! | 0x7c00 | This program and its variables |
//! | 0x20_0000 | The stack, which starts at 0x30_0000 and grows down |
//! | 0x30_0000 | What the screen shows, and its lines (screen.rs) |

use core::arch::global_asm;

global_asm!(
    r#"
    .section .boot, "awx"
    .code16
    .global boot_start
boot_start:
    cli
    xorw %ax, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %ss
    movw $0x7c00, %sp
    cld
    ljmp $0, $boot_zero
boot_zero:
    movb %dl, boot_drive

    # Load the rest, at most 32 sectors (16 KiB) at a time.
load_next:
    movw vm_sectors, %cx
    testw %cx, %cx
    jz loaded
    movw $32, %ax
    cmpw %ax, %cx
    jae 1f
    movw %cx, %ax
1:
    movw %ax, packet + 2
    subw %ax, vm_sectors
    movw $packet, %si
    movb boot_drive, %dl
    movb $0x42, %ah
    int $0x13
    jc load_failed
    addw $0x400, packet + 6
    addw $32, packet + 8
    jmp load_next

load_failed:
    movw $load_message, %si
1:
    lodsb
    testb %al, %al
    jz 2f
    movb $0x0e, %ah
    movw $7, %bx
    int $0x10
    jmp 1b
2:
    hlt
    jmp 2b

loaded:
    movw $3, %ax                # the 80 x 25 text screen
    int $0x10
    pushw %es
    movw $0x1130, %ax           # where the letters of 8 x 16 are
    movb $6, %bh
    int $0x10
    movw %bp, font_place
    movw %es, font_place + 2
    popw %es
    inb $0x92, %al              # address line 20 on
    orb $2, %al
    andb $0xfe, %al
    outb %al, $0x92

    # Page tables: 4 GiB in pages of 2 MiB. The last one has the devices: no cache.
    movw $0x1000, %di
    movw $0x1800, %cx
    xorl %eax, %eax
    rep stosl
    movl $0x2003, 0x1000
    movl $0x3003, 0x2000
    movl $0x4003, 0x2008
    movl $0x5003, 0x2010
    movl $0x6003, 0x2018
    movl $0x83, %eax
    movw $0x3000, %di
    movw $2048, %cx
1:
    movl %eax, (%di)
    cmpl $0xc0000000, %eax
    jb 2f
    orb $0x18, (%di)
2:
    addl $0x200000, %eax
    addw $8, %di
    loop 1b

    # Straight to 64-bit mode, with the processor's vector registers on.
    lgdt gdt_pointer
    movl $0x620, %eax           # PAE, OSFXSR, OSXMMEXCPT
    movl %eax, %cr4
    movl $0x1000, %eax
    movl %eax, %cr3
    movl $0xc0000080, %ecx
    rdmsr
    orl $0x100, %eax
    wrmsr
    movl $0x80000013, %eax      # paging, protection, vector registers
    movl %eax, %cr0
    ljmp $8, $boot_long

boot_drive: .byte 0
    .global font_place
    .balign 2
font_place: .word 0, 0
load_message: .asciz "invis-box: the disk can't be read"
    .balign 4
packet:     .byte 16, 0
            .word 0, 0, 0x7e0   # sectors, offset, segment
            .quad 1             # the first sector
gdt:        .quad 0, 0x00af9a000000ffff, 0x00cf92000000ffff
gdt_pointer: .word gdt_pointer - gdt - 1
            .long gdt

    # Filled in by scripts/box_disk.py.
    .org boot_start + 432
    .global kernel_sector, kernel_bytes, screen_size
vm_sectors:     .long 0
kernel_sector:  .long 0
kernel_bytes:   .long 0
screen_size:    .word 0, 0, 0
    .org boot_start + 510
    .word 0xaa55

    .code64
boot_long:
    movw $0x10, %ax
    movw %ax, %ds
    movw %ax, %es
    movw %ax, %ss
    xorl %eax, %eax
    movw %ax, %fs
    movw %ax, %gs
    movq $0x300000, %rsp
    movq $bss_start, %rdi
    movq $bss_end, %rcx
    subq %rdi, %rcx
    rep stosb
    call box_main
    ud2

    # A trap of the processor itself, which is a bug here: main.rs reports it.
    .text
    .balign 16
    .global fault_stubs, interrupt_stub
fault_stubs:
    .set vector, 0
    .rept 32
    .balign 16
    pushq $vector
    jmp fault_common
    .set vector, vector + 1
    .endr
fault_common:
    movq (%rsp), %rdi
    movq %rsp, %rsi
    andq $-16, %rsp
    call box_fault

    # The timer and the keyboard only have to wake the processor.
    .balign 16
interrupt_stub:
    pushq %rax
    movb $0x20, %al
    outb %al, $0x20
    popq %rax
    iretq

    # What the compiler expects to find. Short copies are most common.
    .global memcpy, memmove, memset, memcmp, bcmp
memcpy:
    movq %rdi, %rax
    cmpq $16, %rdx
    jb 3f
    movups -16(%rsi,%rdx), %xmm1
    leaq -16(%rdi,%rdx), %r8
1:
    cmpq $16, %rdx
    jbe 2f
    movups (%rsi), %xmm0
    movups %xmm0, (%rdi)
    addq $16, %rsi
    addq $16, %rdi
    subq $16, %rdx
    jmp 1b
2:
    movups %xmm1, (%r8)
    ret
3:
    movq %rdx, %rcx
    rep movsb
    ret
memmove:
    movq %rdi, %rax
    movq %rdx, %rcx
    cmpq %rsi, %rdi
    ja 1f
    rep movsb
    ret
1:
    leaq -1(%rdi,%rcx), %rdi
    leaq -1(%rsi,%rcx), %rsi
    std
    rep movsb
    cld
    ret
memset:
    movq %rdi, %r8
    movl %esi, %eax
    movq %rdx, %rcx
    rep stosb
    movq %r8, %rax
    ret
memcmp:
bcmp:
    xorl %eax, %eax
1:
    testq %rdx, %rdx
    jz 2f
    movzbl (%rdi), %eax
    movzbl (%rsi), %ecx
    incq %rdi
    incq %rsi
    decq %rdx
    subl %ecx, %eax
    jz 1b
2:
    ret
"#,
    options(att_syntax)
);
