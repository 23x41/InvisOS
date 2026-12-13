.PHONY: check build test invis clean

check:
	./scripts/check.sh

build:
	cargo build --workspace --locked

test:
	./scripts/test.sh

invis:
	./scripts/assemble.sh

clean:
	cargo clean
	rm -rf build
