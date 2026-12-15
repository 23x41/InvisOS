# Scripts and settings {#scripts}

The `make` commands are thin. The work happens in `scripts/`:

| File | Run by | Job |
| --- | --- | --- |
| `check.sh` | `make check` | Looks for tools, validates opcodes, runs `cargo check` offline |
| `check_opcodes.py` | `check.sh`, the hook | Checks fields, ranges, duplicates and operand kinds in `opcodes.yaml` |
| `test.sh` | `make test`, the hook | All tests, including linking and booting the kernel. With `--files`, only those about files |
| `check_invisible.py` | `test.sh` | Looks for characters where they don't belong |
| `assemble.sh` | `make invis` | Assembles every `.iasm` in `kernel`, `drivers`, `userspace` and `tests` |
| `build_manual.py` | `make manual`, `test.sh --check` | Builds this PDF, or checks that it is current |
| `hooks/pre-commit` | git | Exports what is staged to a temporary directory and checks it there |

The hook looks at a clean export because the working files can differ from what is staged.

Other settings:

| File | Purpose |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | The workspace. Version 0.0.0, Rust edition 2024, never published |
| `.gitattributes` | Keeps git from altering `.i` files and the PDF |
| `.editorconfig` | Keeps editors from altering `.i` files and `docs/PLAN.md` |
| `.gitignore` | Leaves out `target/`, `build/` and generated images |

`cargo fmt` and `cargo clippy` aren't part of the workflow, as they weren't installed on the
development machine when the project was set up.

The license is MIT; see `LICENSE`.
