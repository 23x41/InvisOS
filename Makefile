.PHONY: check build test invis kernel manual hooks clean

check:
	./scripts/check.sh

build:
	cargo build --workspace --locked

test:
	./scripts/test.sh

invis:
	./scripts/assemble.sh

# The kernel image, from the committed .i files.
kernel: build
	mkdir -p build
	target/debug/invis-ld --base 0x8000_0000_0000 kernel/*.i -o build/kernel.i

manual:
	python3 scripts/build_manual.py

hooks:
	git config core.hooksPath scripts/hooks

clean:
	cargo clean
	rm -rf build
