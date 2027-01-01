.PHONY: check build test invis kernel userspace run enlarge virtualbox ova manual trust reliquary rebirth hooks clean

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
	target/debug/invis-ld --base 0x8000_0000_0000 kernel/*.i drivers/*.i -o build/kernel.i

# The programs, linked into build/root with the paths they get when InvisOS boots.
userspace: build
	./scripts/userspace.sh

# Boots InvisOS to the shell. Ctrl-] stops the VM.
run:
	./scripts/boot.sh

# Makes the disk of make run larger, and keeps every file: make enlarge SIZE=512M. 256M if not given.
enlarge:
	./scripts/enlarge.sh $(SIZE)

# Boots InvisOS in VirtualBox, without Linux underneath, from the same disk.
virtualbox:
	./scripts/virtualbox.sh

# Makes build/InvisOS.ova, a machine with a new disk for VirtualBox, for people without Rust.
ova:
	./scripts/ova.sh

manual:
	python3 scripts/build_manual.py

# Packs and signs what is in packages/, for relic. Only with the owner's key.
reliquary: build
	python3 scripts/reliquary.py

# Makes a release of what is here, for InvisOS to renew itself. Only with the owner's key.
rebirth: kernel userspace
	@[ -n "$(ABOUT)" ] || { echo 'rebirth: say what is new: make rebirth ABOUT="a better kernel"' >&2; exit 1; }
	python3 scripts/rebirth.py "$(ABOUT)"

# Renews the list of authorities for HTTPS, from Debian's package ca-certificates.
trust:
	python3 scripts/trust.py

hooks:
	git config core.hooksPath scripts/hooks
	git config diff.veil.textconv 'python3 scripts/veil.py show'

clean:
	cargo clean
	rm -rf build
