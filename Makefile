# Tool pins. The ecosystem pins (.python-version, pyproject.toml and uv.lock) are not repeated here.
UV_VERSION := 0.13.10
INSTALL_BROWSERS ?= 1
# Node, the secondary toolchain, is pinned by .node-version and baseline/package-lock.json.
NODE_VERSION := $(shell cat .node-version)
NODE_DIR     := $(CURDIR)/.tools/node-v$(NODE_VERSION)-linux-x64
export PATH  := $(NODE_DIR)/bin:$(PATH)
SUDO         := $(shell [ "$$(id -u)" = 0 ] || echo sudo)

VERSION_TAG ?= v0.0.0
VERSION     := $(VERSION_TAG:v%=%)
PRODUCTION  ?= songs/danny-boy/production.json
STRICT_PREFLIGHT ?= 0
STRICT_FLAG = $(if $(filter 1,$(STRICT_PREFLIGHT)),--strict)
PROSODY_PAGE ?= build/production-prosody.html
# Keep test media out of the release upload directory.
BUILD       := build
TEST_DIST   := $(BUILD)/verification
DIST        := $(if $(FIXTURE_PACKAGE),$(TEST_DIST),dist)
FILM_MIX := $(BUILD)/film.wav
LOSSLESS_MIX := $(if $(FIXTURE_PACKAGE),$(FILM_MIX),$(BUILD)/wild-rover.wav)
UV          := uv run --locked
export COVERAGE_FILE := $(CURDIR)/.coverage
# The fitter launches workers from a temporary directory outside the checkout.
export COVERAGE_RCFILE := $(CURDIR)/pyproject.toml
# Measure the Python package stages during verification.
STAGE        = $(UV) $(if $(COVER_PACKAGE),sh -c 'exec coverage run "$$(command -v "$$0")" "$$@"')

SHELL := bash
.SHELLFLAGS := -euo pipefail -c
.DEFAULT_GOAL := verify
.PHONY: install check verify verify-release check-deliverables audio package test test-fast fmt docs-check export prosody

# install sets up the programs that the other targets call. It changes the
# machine, so it refuses to run outside a CI runner, a container or a
# dedicated virtual machine.
install:
	@if [ "$${CI:-}" != true ] && [ "$${DEDICATED_ENVIRONMENT:-}" != 1 ] && [ ! -e /.dockerenv ]; then \
		echo "install changes the machine. Run it in CI, in a container or in a dedicated virtual machine (set DEDICATED_ENVIRONMENT=1 there)."; \
		exit 1; \
	fi
	python3 -m pip install --disable-pip-version-check --quiet "uv==$(UV_VERSION)"
	uv sync --locked --no-install-project
ifeq ($(INSTALL_BROWSERS),1)
	uv run --no-sync playwright install --with-deps chromium firefox webkit
	$(SUDO) apt-get install -y --no-install-recommends pulseaudio
endif
	@if [ ! -x $(NODE_DIR)/bin/node ]; then \
		mkdir -p .tools && cd .tools && \
		curl -fsSLO https://nodejs.org/dist/v$(NODE_VERSION)/node-v$(NODE_VERSION)-linux-x64.tar.xz && \
		curl -fsSL https://nodejs.org/dist/v$(NODE_VERSION)/SHASUMS256.txt | grep " node-v$(NODE_VERSION)-linux-x64.tar.xz$$" | sha256sum -c - && \
		tar -xJf node-v$(NODE_VERSION)-linux-x64.tar.xz && rm node-v$(NODE_VERSION)-linux-x64.tar.xz; \
	fi
	npm ci --prefix baseline
	rustup show active-toolchain

# Static checks used by both verification tiers.
check:
	cargo fmt --all --check
	$(UV) ruff format --check
	$(UV) ruff check
	$(UV) python -m repochecks.audit
	cd baseline && npm exec --no -- prettier --check .
	cd baseline && npm exec --no -- eslint --max-warnings 0 eslint.config.js
	npm audit --prefix baseline

# Offline study. The caller supplies a cleared copy of the research data.
.PHONY: expression-study
expression-study:
	@test -n "$(RAVDESS)" || { echo "Set RAVDESS to the directory containing Actor_01 and its peers." >&2; exit 1; }
	$(UV) python -m pytest -q --import-mode=prepend benchmarks/expression/test_study.py
	OPENBLAS_NUM_THREADS=1 $(UV) python benchmarks/expression/study.py "$(RAVDESS)"

.PHONY: effort-study
effort-study:
	@test -n "$(VOCALSET_TABLES)" || { echo "Set VOCALSET_TABLES to the directory containing both CSV files." >&2; exit 1; }
	$(UV) python -m pytest -q --import-mode=prepend benchmarks/expression/test_effort.py
	$(UV) python benchmarks/expression/effort.py "$(VOCALSET_TABLES)"

.PHONY: word-study
word-study:
	@test -n "$(RAVDESS)" && test -n "$(JAMENDO)" || { echo "Set RAVDESS and JAMENDO to the two study roots." >&2; exit 1; }
	$(UV) python -m pytest -q --import-mode=prepend benchmarks/expression/test_study.py
	$(UV) python benchmarks/expression/boundaries.py "$(JAMENDO)"
	OPENBLAS_NUM_THREADS=1 $(UV) python benchmarks/expression/local.py "$(RAVDESS)"

# Fast feedback for the tests that can run directly from a clean checkout.
test-fast: check
	$(UV) pytest -q --durations=10 tests/score tests/repochecks tests/concert/diction tests/concert/performance

# verify is the check to run before finishing any change. It never rewrites
# tracked files. The coverage floor is fail_under in pyproject.toml.
verify: check
	$(MAKE) covered-singers
	$(MAKE) test
	$(UV) coverage combine --quiet
	$(UV) coverage report
	$(MAKE) check-deliverables FIXTURE_PACKAGE=1
	$(MAKE) rust-check EDITOR_VERIFY_PAGE="$(abspath $(TEST_DIST)/prosody-editor_$(VERSION).html)"
	$(MAKE) javascript-verify

.PHONY: javascript-verify
javascript-verify:
	$(MAKE) production-editor
	CONCERT_TEST_DIST="$(abspath $(TEST_DIST))" CONCERT_CHROMIUM="$${CONCERT_CHROMIUM:-$$($(UV) python -c 'from playwright.sync_api import sync_playwright; p = sync_playwright().start(); print(p.chromium.executable_path); p.stop()')}" \
		npm exec --prefix baseline -- vitest run --coverage --config baseline/vitest.config.mjs \
		--reporter=default --reporter=json --outputFile.json=$(BUILD)/javascript-test-results.json
	node -e 'const report = require("./$(BUILD)/javascript-test-results.json"); if (report.numPendingTests || report.numTodoTests) throw new Error("JavaScript tests were skipped");'

# Tags build the release media once and exercise the files that will ship.
verify-release: package
	$(UV) pytest -q -p no:cacheprovider tests/e2e
	$(MAKE) check-deliverables
	$(MAKE) verify-editor EDITOR_VERIFY_PAGE="$(abspath $(DIST)/prosody-editor_$(VERSION).html)"

check-deliverables:
	cd $(DIST) && sha256sum --check --strict SHA256SUMS
	$(UV) baselinecheck $(DIST)/bide_$(VERSION).html
	$(UV) baselinecheck $(DIST)/prosody-editor_$(VERSION).html
	$(MAKE) docs-check

# Build the selected audio production and its shared timing without film tooling.
TAKE ?= $(BUILD)/take
.PHONY: reference-audio native-cli
audio: native-cli
	"$(NATIVE_ENGINE)" render "$(PRODUCTION)" --build "$(TAKE)" $(STRICT_FLAG)

# Offline experiments and deliberate fixture capture use the independent renderer.
reference-audio:
	$(UV) python -m concert.performance.render --fit --production "$(PRODUCTION)" $(STRICT_FLAG)

# Native renders require a fresh destination. Keep the release inputs only.
FILM_SONG := $(if $(FIXTURE_PACKAGE),row-home,danny-boy)
package: native-cli
	@mkdir -p "$(BUILD)"
	@work=$$(mktemp -d "$(BUILD)/package.XXXXXXXX"); trap 'rm -rf "$$work"' EXIT; \
		$(if $(FIXTURE_PACKAGE),,"$(NATIVE_ENGINE)" render songs/wild-rover/production.json --build "$$work/download" $(STRICT_FLAG) >/dev/null; mv "$$work/download/mix.wav" "$(LOSSLESS_MIX)";) \
		"$(NATIVE_ENGINE)" render songs/$(FILM_SONG)/production.json --build "$$work/film" --film $(STRICT_FLAG) >/dev/null; \
		$(STAGE) concert-timeline "$$work/film/manifest.json"; \
		mv "$$work/film/mix.wav" "$(FILM_MIX)"
	rm -rf $(DIST)
	mkdir -p $(DIST)
	$(STAGE) concert-flac $(LOSSLESS_MIX) $(DIST)/wild-rover_$(VERSION).flac --lossless --title "$(if $(FIXTURE_PACKAGE),Row Home,The Wild Rover)"
	$(STAGE) concert-flac $(FILM_MIX) $(BUILD)/song.flac --requant --max-bytes 9000000 --title "$(if $(FIXTURE_PACKAGE),Row Home,Danny Boy)"
	$(STAGE) concert-page --version $(VERSION) --out $(BUILD)/bide.html
	cp $(BUILD)/bide.html $(DIST)/bide_$(VERSION).html
	$(MAKE) prosody PROSODY_PAGE="$(DIST)/prosody-editor_$(VERSION).html"
	@if [ -n "$$(ls -A $(DIST))" ]; then (cd $(DIST) && find . -type f ! -name SHA256SUMS -printf '%P\n' | LC_ALL=C sort | xargs -d '\n' sha256sum -- > SHA256SUMS); fi

# test packages, then runs every test under coverage with the timeout of the
# Python profile. A skipped test fails the run (tests/conftest.py).
test:
	rm -f .coverage .coverage.*
	$(MAKE) package FIXTURE_PACKAGE=1 COVER_PACKAGE=1
	CONCERT_TEST_DIST=$(abspath $(TEST_DIST)) CONCERT_TEST_MIX=$(abspath $(FILM_MIX)) \
		$(UV) coverage run -m pytest -p no:cacheprovider --durations=20

# export draws the whole film in headless Chromium and encodes it with the
# song as an MP4 in build/. It is slow without a GPU.
export: package
	$(UV) concert-record $(BUILD)/bide.mp4 $(BUILD)/song.flac

fmt:
	$(UV) ruff format

docs-check:
	$(UV) doccheck . $(DIST) --version $(VERSION)

# The room experiment runs on Linux using Cargo, the pinned Rust targets and Chromium.
ROOM_FIXTURES ?= $(BUILD)/i30-fixtures
ROOM_RUST_BUILD := $(abspath $(BUILD)/i30-rust)
.PHONY: room-build room-verify
room-build:
	cd crates/room && cargo clippy --locked --all-targets --target-dir "$(ROOM_RUST_BUILD)" -- -D warnings
	cd crates/room && cargo clippy --locked --lib --target wasm32-unknown-unknown --target-dir "$(ROOM_RUST_BUILD)" -- -D warnings
	cd crates/room && cargo build --locked --release --target-dir "$(ROOM_RUST_BUILD)"
	cd crates/room && cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir "$(ROOM_RUST_BUILD)"

room-verify: room-build
	cd crates/room && cargo test --locked --target-dir "$(ROOM_RUST_BUILD)"
	mkdir -p "$(BUILD)"
	results=$$(mktemp -d "$(BUILD)/i30-results.XXXXXX"); \
		echo "Room benchmark results in $$results"; \
		for name in row-home danny-boy; do \
			fixture="$(ROOM_FIXTURES)/$$name"; \
			$(UV) python benchmarks/i30_room.py replay "$$fixture" "$$results/python/$$name"; \
			$(UV) python benchmarks/i30_room.py check "$$fixture" "$$results/python/$$name"; \
			$(UV) python benchmarks/i30_targets.py native "$$fixture" "$$results/native/$$name" "$(ROOM_RUST_BUILD)/release/concert-room"; \
			$(UV) python benchmarks/i30_targets.py browser "$$fixture" "$$results/browser/$$name" "$(ROOM_RUST_BUILD)/wasm32-unknown-unknown/release/concert_room.wasm"; \
		done

# The voice experiment replays the frozen control frames against Python.
VOICE_FIXTURE ?= $(BUILD)/i31/fixture
VOICE_RUST_BUILD := $(abspath $(BUILD)/i31-rust)
.PHONY: voice-build voice-verify
voice-build:
	cd crates/voice && cargo clippy --locked --all-targets --target-dir "$(VOICE_RUST_BUILD)" -- -D warnings
	cd crates/voice && cargo clippy --locked --lib --target wasm32-unknown-unknown --target-dir "$(VOICE_RUST_BUILD)" -- -D warnings
	cd crates/voice && cargo build --locked --release --target-dir "$(VOICE_RUST_BUILD)"
	cd crates/voice && cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir "$(VOICE_RUST_BUILD)"

voice-verify: voice-build
	mkdir -p "$(BUILD)"
	results=$$(mktemp -d "$(BUILD)/i31-results.XXXXXX"); \
		echo "Voice benchmark results in $$results"; \
		$(UV) python benchmarks/i31_voice.py replay "$(VOICE_FIXTURE)" "$$results/python"; \
		$(UV) python benchmarks/i31_voice.py check "$(VOICE_FIXTURE)" "$$results/python"; \
		$(UV) python benchmarks/i31_targets.py native "$(VOICE_FIXTURE)" "$$results/native" "$(VOICE_RUST_BUILD)/release/concert-voice"; \
		$(UV) python benchmarks/i31_targets.py browser "$(VOICE_FIXTURE)" "$$results/browser" "$(VOICE_RUST_BUILD)/wasm32-unknown-unknown/release/concert_voice.wasm"

VOICE_AUDITION ?= $(BUILD)/danny-boy-line-12-offline.html
.PHONY: voice-audition
voice-audition: voice-build
	$(UV) python benchmarks/i31_audition.py "$(VOICE_FIXTURE)" "$(VOICE_RUST_BUILD)/wasm32-unknown-unknown/release/concert_voice.wasm" "$(VOICE_AUDITION)"

VOICE_AUDITION_PLAN ?= $(BUILD)/i31-song/plan
VOICE_AUDITION_PAGE ?= $(BUILD)/leaving-of-liverpool-editor.html
.PHONY: prosody-audition
prosody-audition: voice-build
	$(UV) python benchmarks/i31_song_audition.py "$(VOICE_AUDITION_PLAN)" "$(VOICE_RUST_BUILD)/wasm32-unknown-unknown/release/concert_voice.wasm" "$(VOICE_RUST_BUILD)/release/concert-voice" "$(VOICE_AUDITION_PAGE)"

HARP_RUST_BUILD := $(abspath $(BUILD)/i31-harp)
.PHONY: harp-build rust-verify voice-edit-sweep
harp-build:
	cd crates/harp && cargo clippy --locked --all-targets --target-dir "$(HARP_RUST_BUILD)" -- -D warnings
	cd crates/harp && cargo clippy --locked --lib --target wasm32-unknown-unknown --target-dir "$(HARP_RUST_BUILD)" -- -D warnings
	cd crates/harp && cargo build --locked --release --target-dir "$(HARP_RUST_BUILD)"
	cd crates/harp && cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir "$(HARP_RUST_BUILD)"

voice-edit-sweep: prosody-audition
	$(UV) python benchmarks/i31_plan_verify.py "$(VOICE_AUDITION_PLAN)" "$(VOICE_AUDITION_PAGE)" "$(VOICE_RUST_BUILD)/release/concert-voice" --all-lines

PRODUCTION_RUST_BUILD := $(abspath $(BUILD)/i31-production)
PRODUCTION_WASM := $(PRODUCTION_RUST_BUILD)/wasm32-unknown-unknown/release/concert_production.wasm
PRODUCTION_EDITOR ?= $(BUILD)/row-home-editor.html
.PHONY: production-build production-editor
production-build:
	cd crates/production && cargo clippy --locked --all-targets --target-dir "$(PRODUCTION_RUST_BUILD)" -- -D warnings
	cd crates/production && cargo clippy --locked --lib --target wasm32-unknown-unknown --target-dir "$(PRODUCTION_RUST_BUILD)" -- -D warnings
	cd crates/production && cargo build --locked --release --target-dir "$(PRODUCTION_RUST_BUILD)"
	cd crates/production && cargo build --locked --release --lib --target wasm32-unknown-unknown --target-dir "$(PRODUCTION_RUST_BUILD)"

production-editor: voice-build production-build
	$(UV) python benchmarks/parity.py "$(VOICE_RUST_BUILD)/wasm32-unknown-unknown/release/concert_voice.wasm" "$(VOICE_RUST_BUILD)/release/concert-voice" "$(PRODUCTION_WASM)" "$(BUILD)/production-editor" "$(PRODUCTION_EDITOR)" --version "$(VERSION)"

rust-verify: covered-singers
	$(MAKE) rust-check

.PHONY: rust-check
rust-check: voice-build room-build harp-build production-build
	$(UV) python -u benchmarks/rust_verify.py "$(VOICE_RUST_BUILD)/wasm32-unknown-unknown/release/concert_voice.wasm" "$(ROOM_RUST_BUILD)/wasm32-unknown-unknown/release/concert_room.wasm" "$(HARP_RUST_BUILD)/wasm32-unknown-unknown/release/concert_harp.wasm" "$(PRODUCTION_WASM)" "$(VOICE_RUST_BUILD)/release/concert-voice" "$(COVERED_COMPILER)" $(FIT_PROFILES)

# Keep absolute checkout and dependency-cache paths out of the shipped binaries.
EDITOR_FLAGS = RUSTC_WRAPPER="$(CURDIR)/crates/engine/rustc.sh"
SINGER_BUILD := $(abspath $(BUILD)/singer-compiler)
SINGER_COMPILER := $(SINGER_BUILD)/release/concert-fit
SINGER_INPUTS := $(wildcard singers/*/profile.json)
SINGER_VOICES := $(patsubst singers/%/profile.json,$(BUILD)/voices/%.voice,$(SINGER_INPUTS))

COVERED_BUILD := $(abspath $(BUILD)/fit-coverage)
COVERED_COMPILER := $(COVERED_BUILD)/release/concert-fit
FIT_PROFILES := $(addprefix $(COVERED_BUILD)/,baritone.profraw soprano-2.profraw)

$(SINGER_COMPILER) $(COVERED_COMPILER): Makefile $(shell find crates/fit/src crates/voice/src -name '*.rs') Cargo.lock Cargo.toml crates/engine/rustc.sh crates/fit/Cargo.toml crates/voice/Cargo.toml rust-toolchain.toml
	cd crates/fit && $(FIT_FLAGS) cargo build --locked --release --target-dir "$(abspath $(@D)/..)"

$(SINGER_COMPILER): private FIT_FLAGS := $(EDITOR_FLAGS)
$(COVERED_COMPILER): private FIT_FLAGS := RUSTFLAGS="-C instrument-coverage"

# Produce the two measured voices before packaging. Later stages reuse these files.
.PHONY: covered-singers $(FIT_PROFILES)
covered-singers: $(FIT_PROFILES)
$(FIT_PROFILES): $(COVERED_BUILD)/%.profraw: singers/%/profile.json $(COVERED_COMPILER) $(SINGER_COMPILER)
	@rm -f "$@.tmp"
	$(call fit_voice,LLVM_PROFILE_FILE="$@.tmp" "$(COVERED_COMPILER)",$(BUILD)/voices/$*.voice)
	test -s "$@.tmp" && mv "$@.tmp" "$@"

.PHONY: compiled-singers verify-singers
compiled-singers: $(SINGER_VOICES)

verify-singers: compiled-singers
	@set -e; for file in $(SINGER_VOICES); do singer=$$(basename "$$file" .voice); cmp "$$file" "singers/$$singer/compiled.voice"; done

define fit_voice
	@mkdir -p "$(dir $(2))"
	@set -e; out=$$(mktemp "$(2).XXXXXXXX"); trap 'rm -f "$$out"' EXIT; $(1) "$<" "$$out"; mv "$$out" "$(2)"
endef

$(BUILD)/voices/%.voice: singers/%/profile.json $(wildcard singers/*/targets.json) $(SINGER_COMPILER)
	$(call fit_voice,"$(SINGER_COMPILER)",$@)

EDITOR_RUST_BUILD := $(abspath $(BUILD)/editor-engine)
NATIVE_ENGINE := $(EDITOR_RUST_BUILD)/release/concert-native
.PHONY: editor-diction-verify native-engine
native-engine: native-cli
	cargo clippy --locked -p concert-cli -p concert-engine --all-targets -- -D warnings

native-cli:
	cargo build --locked -p concert-cli --release --target-dir "$(EDITOR_RUST_BUILD)"
	ln -sf concert-native "$(EDITOR_RUST_BUILD)/release/concert"

editor-diction-verify: native-engine
	$(UV) python benchmarks/verify_check.py "$(EDITOR_RUST_BUILD)/release/concert"
	cargo clippy --locked -p concert-fit --all-targets -- -D warnings
	cargo clippy --locked -p concert-wasm --lib --target wasm32-unknown-unknown -- -D warnings
	cd crates/wasm && $(EDITOR_FLAGS) cargo build --locked --lib --release --target wasm32-unknown-unknown --target-dir "$(EDITOR_RUST_BUILD)"
	CONCERT_NATIVE="$(NATIVE_ENGINE)" $(UV) python benchmarks/verify_diction.py "$(EDITOR_RUST_BUILD)/wasm32-unknown-unknown/release/concert_wasm.wasm"

rust-check: editor-diction-verify

# Build the offline editor without rendering the songs.
.PHONY: bundled-editor
bundled-editor: prosody

prosody: compiled-singers native-engine
	cd crates/wasm && $(EDITOR_FLAGS) cargo build --locked --lib --release --target wasm32-unknown-unknown --target-dir "$(EDITOR_RUST_BUILD)"
	$(UV) python benchmarks/production_editor.py "$(EDITOR_RUST_BUILD)/wasm32-unknown-unknown/release/concert_wasm.wasm" "$(PROSODY_PAGE)" "$(BUILD)/voices" "$(VERSION)" "$(NATIVE_ENGINE)"

.PHONY: verify-editor
verify-editor: verify-singers native-engine
ifeq ($(EDITOR_VERIFY_PAGE),)
	$(MAKE) prosody
endif
	node baseline/tests/verify_editor_engine.mjs "$(or $(EDITOR_VERIFY_PAGE),$(PROSODY_PAGE))" --compiler "$(SINGER_COMPILER)" --native "$(NATIVE_ENGINE)" > "$(BUILD)/editor-pcm.json"
	diff -u benchmarks/fixtures/editor-pcm.json "$(BUILD)/editor-pcm.json"

rust-check: verify-editor
