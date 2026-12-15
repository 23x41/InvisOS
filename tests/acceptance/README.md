# tests/acceptance

Acceptance tests, written as invisible programs and run by `make test`. Each
`NAME.iasm` has its `NAME.i` and one of:

- `NAME.expected`: the exact console output; the program must exit with status 0
- `NAME.trap`: the trap message; the program must trap

A directory `NAME/` holds modules that are linked into one program, followed by any
`.i` files that `NAME/link` lists, one path per line.

`cpu` checks instructions one by one and exits with the number of the first failure.
