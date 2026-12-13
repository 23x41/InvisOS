.PHONY: check build test invis hooks clean

check:
	./scripts/check.sh

build:
	cargo build --workspace --locked

test:
	./scripts/test.sh

invis:
	./scripts/assemble.sh

hooks:
	git config core.hooksPath scripts/hooks

clean:
	cargo clean
	rm -rf build
