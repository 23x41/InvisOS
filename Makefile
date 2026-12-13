.PHONY: check build test invis manual hooks clean

check:
	./scripts/check.sh

build:
	cargo build --workspace --locked

test:
	./scripts/test.sh

invis:
	./scripts/assemble.sh

manual:
	python3 scripts/build_manual.py

hooks:
	git config core.hooksPath scripts/hooks

clean:
	cargo clean
	rm -rf build
