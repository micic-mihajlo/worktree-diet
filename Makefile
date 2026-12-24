# `make` builds build/worktree-diet. `make check` runs every check. See README.md for what you need installed.

BLOOD ?= blood
CARGO ?= cargo

# The bindings generator has to match the wasm-bindgen the page is locked to.
BINDGEN_VERSION := $(shell sed -n '/^name = "wasm-bindgen"$$/{n;s/[^0-9.]//g;p;}' page/Cargo.lock)
BINDGEN := build/tools/wasm-bindgen-$(BINDGEN_VERSION)/bin/wasm-bindgen
WASM := page/target/wasm32-unknown-unknown/release/page.wasm
PAGE := src/page_files/index.blood
PAGE_SOURCES := $(shell find page/src page/fonts -type f) page/index.html page/Cargo.toml page/Cargo.lock

build/worktree-diet: $(PAGE) $(wildcard src/*.blood) package.blood
	$(BLOOD) build -o $@

$(PAGE): $(PAGE_SOURCES) scripts/embed_page.blood | $(BINDGEN)
	cd page && $(CARGO) build --locked --release --target wasm32-unknown-unknown
	rm -rf build/page $(@D)
	$(BINDGEN) --target web --no-typescript --out-dir build/page --out-name app $(WASM)
	cp -R page/index.html page/fonts build/page/
	rm build/page/fonts/LICENSE.txt
	find build/page -type f -exec gzip -9nf {} +
	$(BLOOD) run scripts/embed_page.blood -- build/page $(@D)

$(BINDGEN):
	cd page && $(CARGO) install wasm-bindgen-cli --version $(BINDGEN_VERSION) --locked --root $(CURDIR)/$(@D)/..

.PHONY: check lint test smoke clean

check: lint test smoke

lint: $(PAGE)
	$(BLOOD) check
	$(BLOOD) lint src
	cd page && $(CARGO) fmt --check
	cd page && $(CARGO) clippy --locked --target wasm32-unknown-unknown -- -D warnings

test: $(PAGE)
	$(BLOOD) test src
	cd page && $(CARGO) test --locked

# Runs the executable from another directory and checks the page and API over HTTP.
smoke: build/worktree-diet
	cd page && $(CARGO) test --locked -- --ignored

clean:
	rm -rf build page/target src/page_files
