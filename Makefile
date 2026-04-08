.PHONY: build install uninstall clean dev

PLUGIN_DIR := $(HOME)/.config/opendeck/plugins/dev.penguin.youtube.sdPlugin

build:
	. $$HOME/.cargo/env && cargo build --release

install: build
	mkdir -p $(PLUGIN_DIR)
	cp target/release/youtube-opendeck $(PLUGIN_DIR)/youtube-opendeck-x86_64-unknown-linux-gnu
	cp -r plugin/* $(PLUGIN_DIR)/

uninstall:
	rm -rf $(PLUGIN_DIR)

clean:
	cargo clean

dev:
	. $$HOME/.cargo/env && cargo build
	mkdir -p $(PLUGIN_DIR)
	cp target/debug/youtube-opendeck $(PLUGIN_DIR)/youtube-opendeck-x86_64-unknown-linux-gnu
	cp -r plugin/* $(PLUGIN_DIR)/
