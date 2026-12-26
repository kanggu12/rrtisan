# Everyday tasks, for a machine with Rust, Node.js 24, and Docker for the tests in other browsers.

.PHONY: build web check ui browsers hashes notices badges

## build: the pages, and the program with them in it: target/release/rrtisan
build: web
	cd crates && cargo build --release --locked -p rrtisan

## web: the pages, in web/dist
web:
	sh scripts/web.sh

## check: everything CI checks on every system before a change goes in
check:
	sh scripts/check.sh

## ui: what a person does on the pages, in Chromium
ui: test/ui/node_modules
	sh scripts/ui.sh

## browsers: the same in Firefox and WebKit, in a container that is gone after
browsers: test/ui/node_modules
	sh scripts/browsers.sh

## hashes: crates/engine/tests/hashes.txt again, after a change of what a planner does
hashes:
	cd crates && RRTISAN_WRITE_HASHES=1 cargo test --test repeat

## notices: docs/THIRD_PARTY_NOTICES.md from what a release is built from
notices:
	node scripts/docs/notices.mjs

## badges: the README's badges and install commands, for the newest release in CHANGELOG.md
badges:
	sh scripts/docs/badges.sh

test/ui/node_modules: test/ui/package-lock.json
	cd test/ui && npm ci --no-audit --no-fund
	touch $@
