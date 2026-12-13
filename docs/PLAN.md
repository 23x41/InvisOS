InvisOS Plan: 216-Opcode Invisible-Character Language + Production-Grade Operating System

1. Mission and Constraints
Build a complete, modern-ish operating system whose entire kernel, drivers, userspace, and applications are expressed solely in an esoteric language whose source consists only of six zero-width Unicode characters. 

Every opcode is a fixed triplet of these characters, yielding exactly 216 opcodes. 

The system must support multitasking, virtual memory, a hierarchical file system, device drivers, networking stubs, a shell, and user processes;  functionally comparable to a minimal Unix-like or microkernel OS (think early Minix or a stripped Linux) while remaining fully invisible when rendered. 

Target is production-quality code that an agent can implement, test, and extend. All source files appear empty to the naked eye; tooling must make development practical.

2. Character Set and Encoding
Six canonical invisible characters (stable across most Unicode-aware environments):  
- `A` = U+200B ZERO WIDTH SPACE  
- `B` = U+200C ZERO WIDTH NON-JOINER  
- `C` = U+200D ZERO WIDTH JOINER  
- `D` = U+2060 WORD JOINER  
- `E` = U+FEFF ZERO WIDTH NO-BREAK SPACE  
- `F` = U+180E MONGOLIAN VOWEL SEPARATOR  

Any other code point is ignored (comments, whitespace, documentation). Programs are pure sequences of these six. An opcode is always exactly three characters, interpreted as a base-6 integer 0–215.

 Numbers, labels, and immediate data are encoded as variable-length sequences of triplets following a dedicated “literal prefix” opcode, using base-6 digits with a terminator triplet. Strings are length-prefixed sequences of 8-bit values packed into base-6. This encoding is dense enough for real kernels yet trivial to parse.

3. Opcode Architecture (216 Instructions)
The instruction set is a hybrid register/stack design optimized for systems programming. 32 general-purpose 64-bit registers (R0–R31), a stack pointer, program counter, flags register, and a set of control/status registers. Memory is byte-addressable with a 48-bit virtual address space. Categories (approximate allocation):

- 0–31: Data movement & stack (MOV, PUSH, POP, LOAD, STORE, LEA, XCHG, clear, sign-extend, zero-extend, atomic exchange).  
- 32–63: Arithmetic & logic (ADD, SUB, MUL, DIV, MOD, AND, OR, XOR, NOT, SHL, SHR, SAR, ROL, ROR, CMP, TEST, NEG, INC, DEC, ADC, SBB).  
- 64–95: Control flow (JMP, JZ, JNZ, JC, JNC, CALL, RET, SYSCALL, SYSRET, LOOP, conditional moves, far jumps for ring changes).  
- 96–127: Memory management & protection (MAP_PAGE, UNMAP, SET_PERMISSIONS, FLUSH_TLB, ALLOCATE_PHYS, FREE_PHYS, COPY_PAGE, ZERO_PAGE, fence instructions).  
- 128–159: Process & scheduling (SPAWN, EXIT, YIELD, WAIT, SIGNAL, SET_PRIORITY, GET_PID, CONTEXT_SAVE, CONTEXT_RESTORE, CREATE_THREAD).  
- 160–191: I/O & devices (IN, OUT, READ_BLOCK, WRITE_BLOCK, INTERRUPT_ACK, SET_IRQ_HANDLER, DMA_SETUP, CLOCK_READ, TIMER_SET).  
- 192–215: System & privileged (HALT, REBOOT, PANIC, LOAD_KERNEL_MODULE, SET_CR3 equivalent for page tables, capability checks, logging, debug traps).

Exact mappings are fixed in a central `opcodes.yaml` so assembler and VM stay in sync. Privileged opcodes trap if executed outside kernel mode. This density supports high-level C-like code compiled down to the ISA.

4. Virtual Machine  
A clean-room 64-bit VM written in a conventional language (Rust or C++ recommended for the host) interprets the invisible bytecode. It implements:  
- Precise exception model (page faults, illegal opcodes, division by zero, privilege violations).  
- Multilevel page tables with copy-on-write and demand paging.  
- Preemptive multitasking via a timer interrupt.  
- Ring 0 (kernel) / Ring 3 (user) protection.  
- Device model: virtual disk, console, network NIC, RTC, and a simple framebuffer.  
- Deterministic execution mode for testing.  
The VM is the only component allowed to use visible source; everything above it is pure invisible language.

5. Memory Model 
Flat 48-bit virtual address space per process. Kernel occupies the top half. User processes get the bottom half with a standard stack, heap, and mmap region. Page size 4 KiB. The kernel maintains a free-page bitmap and a simple buddy allocator for physical frames. Reference counting and a basic slab allocator for kernel objects. No MMU tricks beyond standard page tables; the VM emulates them faithfully.

6. Process and Multitasking Model  
Processes are first-class. Each has its own page tables, open-file table, signal handlers, and priority. The scheduler is a multilevel feedback queue with optional real-time priorities. Context switches save/restore the full register file plus FPU/SIMD state (if later added). Inter-process communication via pipes, shared memory (with explicit mapping), and a simple message-passing mailbox. Threads are lightweight processes sharing an address space. The design supports hundreds of concurrent processes on modest hardware.

7. System Call Interface 
A clean POSIX-inspired syscall table (approximately 80 calls) implemented as a privileged opcode that takes a number in a register and arguments in others. Core set: process (fork/exec/wait/exit/kill), file (open/read/write/close/stat/mkdir/unlink/chdir), memory (brk/mmap/munmap/mprotect), time, signals, and a few OS-specific calls (get_kernel_info, load_module). All syscalls are reentrant and audited. Error codes mirror Unix errno values.

8. File System
A simple but production-viable hierarchical file system (InvisFS). Superblock, inode table, directory entries as linked lists or small B-trees, and extent-based allocation. Supports files, directories, symlinks, and device nodes. Journaling is optional phase-2. The root file system lives on a virtual disk image. Userspace utilities (ls, cat, cp, mkdir) are written in the invisible language and compiled by the assembler.

9. I/O and Device Drivers
Drivers are kernel modules written in the same language and loaded dynamically. Initial drivers:  
- Block device for the virtual disk.  
- Character device for the console (with ANSI escape support).  
- Timer and interrupt controller.  
- Stub network driver with a simple TCP/IP stack later.  
Interrupt handlers are registered via privileged opcodes and run in kernel context with their own stacks.

10. Development Toolchain
- Assembler: readable pseudo-assembly (with visible mnemonics) emits pure invisible source.  
- Linker: resolves labels across object files, produces a bootable image.  
- Compiler (phase 2): a subset of C or a custom systems language targeting the ISA.  
- Debugger: single-step, breakpoints (via trap opcodes), register/memory dumps, with a “reveal” mode that shows invisible characters as escaped sequences.  
- Test harness: golden-file tests and a QEMU-like runner.  
All tools themselves can eventually be rewritten in the invisible language.

11. Boot Process  
A tiny visible bootstrap loader (or a pre-compiled invisible blob) loads the kernel image into memory, sets up initial page tables, switches to 64-bit mode, and jumps to the kernel entry point. The kernel then initializes the allocator, scheduler, root file system, and launches `/sbin/init`. Init starts a login shell. The entire sequence after the first jump is invisible language.

12. Implementation Roadmap  
Phase 0 (2 weeks): Finalize opcode table, write reference VM, assembler, and a “Hello World” that runs and exits.  
Phase 1 (4 weeks): Memory management, page faults, basic process creation, and a minimal scheduler.  
Phase 2 (4 weeks): System call layer, console driver, and a working shell.  
Phase 3 (6 weeks): File system, disk driver, and basic utilities.  
Phase 4 (ongoing): Networking, modules, compiler, and userspace growth.  
Each phase has acceptance tests written as invisible programs.

13. Challenges and Mitigations 
Invisible source is hostile to editors and version control. Mitigations: assembler is the normal development interface; git stores the visible assembly and a binary blob of the invisible form; a pre-commit hook verifies round-tripping. Unicode normalization and paste-stripping are documented; critical blobs are base64-wrapped when necessary. Performance is secondary to correctness; the VM can later be JIT-compiled. Security model is capability-based for future hardening.

14. Success Criteria  
The finished system boots to a multi-user shell, runs concurrent processes, reads/writes files, and can recompile its own userspace utilities;  all while every line of kernel and application source is composed exclusively of the six invisible characters. The plan is complete, self-contained, and ready for an agent to begin implementation immediately.

15. Full Self-Hosting: Everything Invisible
(Added 2026-12-13 at the owner's request. Sections 1-14 are the original plan, unchanged. Where they differ, this section wins.)

The end goal is that all InvisOS code is written in the invisible language: the kernel, drivers, userspace and applications, and also the assembler, linker, debugger, compiler, test runner and the VM itself. This makes the optional rewrite in section 10 a requirement and ends the exception for the VM in section 4.

The first versions of the tools and VM are written in Rust, because nothing can run invisible code until they exist. They are a temporary seed, replaced in this order:
- Stage 1, seed: the Rust VM and tools bring up InvisOS (Phases 0-4).
- Stage 2, tools: the assembler, linker, debugger, compiler and test runner are rewritten in the invisible language and run inside InvisOS.
- Stage 3, VM: the VM is rewritten in the invisible language. At this point it runs on top of the Rust VM.
- Stage 4, native translator: a translator written in the invisible language turns invisible programs into x86-64 machine code. Applied to the invisible VM, it produces a VM that a real processor runs directly.
- Stage 5, Rust retired: InvisOS rebuilds all of itself, including its VM and translator, without Rust.

A processor only runs its own machine code, so the translated VM is stored as a binary. That binary is generated from invisible source and never written by hand. Documentation, repository settings and the opcode table are not code and stay readable.

Success: on a machine without Rust, InvisOS rebuilds its kernel, userspace, tools, translator and VM from invisible source, and a second rebuild using those results is byte-for-byte identical.

16. Three-Character Alphabet, Four-Character Groups
(Added 2026-12-13 at the owner's request, and revised the same day from five-character opcodes and from the letters `A`, `B` and `C` to the symbols `<`, `v` and `>`. Where it differs from sections 1-15, this section wins.)

The language uses three invisible characters instead of six:
- `<` = U+200B ZERO WIDTH SPACE, digit 0
- `v` = U+200C ZERO WIDTH NON-JOINER, digit 1
- `>` = U+200D ZERO WIDTH JOINER, digit 2

U+2060, U+FEFF and U+180E are no longer part of the language and are ignored like any other code point.

Code is read in groups of exactly four characters. A group is a base-3 integer with the first character most significant, 0-80 (`<<<<` to `>>>>`). Where an opcode is expected:
- Groups 0-79 are opcodes 0-79. These are the common instructions.
- Group 80 (`>>>>`) means "look at the next group too". The next group, 0-79, selects opcodes 80-159.
- `>>>> >>>>` is reserved. If 160 opcodes are ever too few, it will start a third page of 80 more, without changing existing programs.

This gives 160 opcodes. Opcode 0 is never assigned, so that running into empty memory traps. Wherever earlier sections say six characters, triplet, base-6 or 216 opcodes, read three characters, four-character group, base-3 and 160 opcodes.

These categories replace the ranges in section 3:
- 0–27: Data movement and stack
- 28–59: Arithmetic and logic
- 60–79: Control flow
- 80–91: Conditional moves and atomics
- 92–103: Memory management and protection
- 104–115: Process and scheduling
- 116–129: I/O and devices
- 130–143: System and privileged
- 144–159: Floating point

Floating point is new. It uses the general registers instead of a separate set.
