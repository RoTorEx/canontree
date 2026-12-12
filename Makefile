.PHONY: install install-local deps-update cargo-target-dir build typecheck lint fmt test check check-map map run version release release-push

CARGO_TARGET_DIR ?= $(CURDIR)/target
export CARGO_TARGET_DIR

install:
	cargo fetch --locked

install-local:
	sh scripts/install.sh --source "$(CURDIR)" $(if $(DIR),--dir "$(DIR)") --no-profile

deps-update:
	cargo update

cargo-target-dir:
	@mkdir -p "$(CARGO_TARGET_DIR)"

build: cargo-target-dir
	cargo build --release --locked

typecheck: cargo-target-dir
	cargo check --locked --all-targets

lint: cargo-target-dir
	cargo clippy --locked --all-targets -- -D warnings

fmt:
	cargo fmt --all

test: cargo-target-dir
	cargo test --locked --all-targets

check-map: build
	"$(CARGO_TARGET_DIR)/release/canontree" check
	"$(CARGO_TARGET_DIR)/release/canontree" check --self-test
	"$(CARGO_TARGET_DIR)/release/canontree" check --root examples/vet-clinic

check: cargo-target-dir
	cargo fmt --all -- --check
	cargo check --locked --all-targets
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked --all-targets
	cargo build --release --locked
	"$(CARGO_TARGET_DIR)/release/canontree" check
	"$(CARGO_TARGET_DIR)/release/canontree" check --self-test
	"$(CARGO_TARGET_DIR)/release/canontree" check --root examples/vet-clinic

map: build
	"$(CARGO_TARGET_DIR)/release/canontree" serve

version: cargo-target-dir
	cargo run --locked -- --version

release:
	python3 -B scripts/release.py

release-push:
	python3 -B scripts/release.py --push
