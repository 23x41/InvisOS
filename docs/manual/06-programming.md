# Writing programs {#programming}

## A complete program

This is `tests/acceptance/hello.iasm`, the program from chapter 2:

```iasm
{{file:tests/acceptance/hello.iasm}}
```

Step by step:

1. `LEA r1, message` puts the address of the text in `r1`. `CALL print` runs the function and
   comes back. Then the program halts with status 0, meaning success.
2. `print` first reads the length, which is a base-27 number. For each group it does
   `length = length * 27 + digit`, until it meets 80, the end marker.
3. For each byte of text it reads two groups, combines them as `high * 27 + low`, and sends
   the result to device register 0, the console.
4. `TEST r2, r2` sets the zero flag if no bytes are left. `RET` returns to the caller.

The data comes after `HALT`, where the program never runs into it.

## Syntax

{{section:docs/ISA.md#Assembly (`.iasm`)}}

A few details worth knowing:

- A label can stand on its own line or before an instruction. It may contain letters, digits,
  `_` and `.`, and can't start with a digit.
- `JMP r1` means "jump to the label named `r1`". To jump to an address held in a register use
  `JMPR r1`; to call one, use `CALLR r1`.
- Register names have no leading zeros: `r5`, not `r05`.
- `ADDI` and `CMPI` take a number; `ADD` and `CMP` take registers. There is no `SUBI`: add a
  negative number instead.
- `.num` is compact but has to be decoded. To reserve working memory, use `.zero N`, which is
  N bytes of zero.
- Don't begin a plain program with a 0 group, for example with `.zero`. Files that begin that
  way are taken for images or objects, so the VM reports `bad header`.
- An `.equ` constant must be defined before it is used. Numbers that several files need go in
  a shared file that each one includes, as `userspace/lib/lib.inc` is for programs. An included
  file shouldn't be named `.iasm`, or it would be assembled on its own as well.

## Common patterns

Repeat something ten times:

```iasm
    LIT r1, 10
again:
    ; ... work that leaves r1 alone ...
    LOOP r1, again
```

Echo the keyboard until the input ends. `IN` gives all ones (-1) at the end:

```iasm
    CLEAR r0                ; device register 0, the console
next:
    IN r1, r0
    CMPI r1, -1
    JZ end
    OUT r0, r1
    JMP next
end:
    HALT r0
```

Keep a register across a call:

```iasm
    PUSH r1
    CALL print
    POP r1
```

Keep a value in memory:

```iasm
    LEA r1, counter
    LOAD64 r2, r1, 0
    INC r2
    STORE64 r1, 0, r2
    CLEAR r0
    HALT r0

counter: .zero 8
```

## Programs in several files

A file that shares labels with others is a *module*. `.global` offers a label and `.extern`
asks for one. All other labels are private, so two modules can both have a `loop`.

The test in `tests/acceptance/linked/` has three modules. `main.iasm` uses labels from the
other two:

```iasm
{{file:tests/acceptance/linked/main.iasm}}
```

`text.iasm` holds only data:

```iasm
{{file:tests/acceptance/linked/text.iasm}}
```

`console.iasm` holds the `print` function shown above with `.global print` in front. To build
and run them:

```sh
cd tests/acceptance/linked
PATH=$PATH:$OLDPWD/target/debug
for m in main text console; do invis-asm $m.iasm -o /tmp/$m.i; done
invis-ld /tmp/console.i /tmp/main.i /tmp/text.i -o /tmp/linked.i
invis-vm /tmp/linked.i
```

```text
{{file:tests/acceptance/linked.expected}}
```

The order of the modules sets their place in memory, not where the program starts. It starts
at the label `start`.

{{section:docs/ISA.md#Modules and linking}}

## Programs for the kernel

Programs that run under the kernel are linked with `--base 0x1_0000` and use system calls
instead of `OUT` and `HALT`. A library takes care of the calls and of strings:
[Writing a program](#writing) shows how, with an example.

## Debugging a program

```sh
target/debug/invis-dbg program.i
target/debug/invis-dbg --input keys.txt build/kernel.i /sbin/init=build/root/sbin/init.i \
    /bin/sh=build/root/bin/sh.i                             # InvisOS, typing keys.txt
```

{{section:docs/ISA.md#Debugging}}

The fastest way to find a bug is usually to put `BREAK` in the assembly just before the
problem, assemble, start the debugger and use `c`. It stops there, and `s` goes on from the
next instruction. A `.i` file has no label names, so use `invis-asm -d` or the `l` command to
find addresses.

This is a real session, one of the project's tests. The commands were `c`, `s` and `c`:

```text
{{file:tests/debugger/trap_break.session}}
```

`=>` marks the next instruction to run and `*` marks a breakpoint. The commands themselves
don't appear because the test types them from a file.
