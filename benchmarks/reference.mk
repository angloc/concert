# Opt-in experiments with the Python reference application and local benchmark inputs.
.PHONY: reference-audio room-verify voice-verify voice-edit-sweep

# Offline experiments and deliberate fixture capture use the independent renderer.
reference-audio:
	$(UV) python -m concert.performance.render --fit --production "$(PRODUCTION)" $(STRICT_FLAG)

# The room experiment runs on Linux using Cargo, the pinned Rust targets and Chromium.
ROOM_FIXTURES ?= $(BUILD)/i30-fixtures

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

voice-edit-sweep: prosody-audition
	$(UV) python benchmarks/i31_plan_verify.py "$(VOICE_AUDITION_PLAN)" "$(VOICE_AUDITION_PAGE)" "$(VOICE_RUST_BUILD)/release/concert-voice" --all-lines
