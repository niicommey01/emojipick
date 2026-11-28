PREFIX ?= $(HOME)/.local
BIN := target/release/emojipick

.PHONY: build test lint data font font-full font-flatpaks font-ghostty fcitx gnome-extension install print-binds uninstall

build:
	cargo build --release

test:
	cargo test
	python3 -m unittest discover -s tools -p 'test_*.py'
	bash -n install.sh
	@for script in scripts/*.sh; do bash -n "$$script" || exit 1; done
	@if command -v niri >/dev/null 2>&1; then niri validate -c niri/emojipick.kdl; fi

lint:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings

data:
	cd tools && python3 gen_data.py --out ../data/emoji.json
	python3 tools/gen_fcitx_data.py

font:
	EMOJIPICK_FONT_VARIANT=lite ./scripts/install-font.sh

font-full:
	EMOJIPICK_FONT_VARIANT=full ./scripts/install-font.sh

font-flatpaks:
	./scripts/font-flatpaks.sh

font-ghostty:
	./scripts/font-ghostty.sh

fcitx:
	./scripts/install-fcitx.sh

gnome-extension:
	install -d $(PREFIX)/share/gnome-shell/extensions/emojipick@nii01/schemas
	install -m644 gnome-extension/emojipick@nii01/metadata.json $(PREFIX)/share/gnome-shell/extensions/emojipick@nii01/
	install -m644 gnome-extension/emojipick@nii01/extension.js $(PREFIX)/share/gnome-shell/extensions/emojipick@nii01/
	install -m644 gnome-extension/emojipick@nii01/schemas/*.xml $(PREFIX)/share/gnome-shell/extensions/emojipick@nii01/schemas/
	glib-compile-schemas $(PREFIX)/share/gnome-shell/extensions/emojipick@nii01/schemas
	@echo "Run: gnome-extensions enable emojipick@nii01"

install: build
	install -Dm755 $(BIN) $(PREFIX)/bin/emojipick
	install -d $(PREFIX)/share/emojipick/icons
	install -m644 assets/icons/*.svg $(PREFIX)/share/emojipick/icons/

print-binds:
	cat niri/emojipick.kdl

uninstall:
	rm -f $(PREFIX)/bin/emojipick
	rm -rf $(PREFIX)/share/emojipick
	rm -rf $(PREFIX)/share/gnome-shell/extensions/emojipick@nii01
