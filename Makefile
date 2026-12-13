.PHONY: check build clean

check:
	./scripts/check.sh

build:
	cargo build --workspace --locked

clean:
	cargo clean
	rm -rf build
