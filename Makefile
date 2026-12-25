# Everyday tasks, for CI and for a machine with Rust, Node.js 24 and Docker for the tests in other browsers.
# CI runs `make check`.

.PHONY: build web check fmt lint test same hashes ui browsers notices badges clean

## build: the engine for browsers, the pages, and the program with them in it: target/release/rrtisan
build: web
	cargo build --release --locked -p rrtisan

## web: the pages with the engine as WebAssembly, in web/dist
web:
	sh scripts/web.sh

## check: everything CI checks before a change goes in
check: fmt lint build test same

fmt: web/node_modules
	cargo fmt --all --check
	node web/node_modules/prettier/bin/prettier.cjs --check --log-level warn .

lint: web/node_modules
	cargo clippy --release --locked --all-targets -- -D warnings
	cd web && npm run --silent lint
	node test/ui/words.mjs

test: web/node_modules
	cargo test --release --locked
	cd web && npm run --silent test

## same: the program and WebAssembly give the same runs, and the server answers everyone
same:
	node test/engine/same.mjs
	node test/server/server.mjs

## hashes: write crates/engine/tests/hashes.txt again, after a change of what a planner does
hashes:
	RRTISAN_WRITE_HASHES=1 cargo test --release --test repeat

## ui: what a person does on the pages, in Chromium
ui: test/ui/node_modules
	sh scripts/ui.sh

## browsers: the same in Firefox and WebKit, in a container that is gone after
browsers: test/ui/node_modules
	sh scripts/browsers.sh

## notices: docs/THIRD_PARTY_NOTICES.md from what a release is built from
notices: web/node_modules
	node scripts/notices.mjs

## badges: the README's badges and install commands, for the newest release in CHANGELOG.md
badges:
	sh scripts/badges.sh

clean:
	cargo clean

web/node_modules: web/package-lock.json
	cd web && npm ci --no-audit --no-fund
	touch $@

test/ui/node_modules: test/ui/package-lock.json
	cd test/ui && npm ci --no-audit --no-fund
	touch $@
