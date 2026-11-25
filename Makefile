PREFIX ?= $(HOME)/.local
BIN := target/release/emojipick

.PHONY: build test lint data font install print-binds uninstall

build:
	cargo build --release

test:
	cargo test
	python3 -m unittest discover -s tools -p 'test_*.py'

lint:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings

data:
	cd tools && python3 gen_data.py --out ../data/emoji.json

font:
	./scripts/install-font.sh

install: build
	install -Dm755 $(BIN) $(PREFIX)/bin/emojipick

print-binds:
	cat niri/emojipick.kdl

uninstall:
	rm -f $(PREFIX)/bin/emojipick
