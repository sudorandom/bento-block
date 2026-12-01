CARGO ?= cargo
GBAFIX ?= agb-gbafix
MISE ?= mise
ROM := bento-block.gba
ELF := block_gba/target/thumbv4t-none-eabi/release/block_gba
SAV ?= bento-block.sav

.PHONY: all proto assets fmt clippy test build rom run inspect-save clean

all: test rom

proto:
	$(MISE) exec -- buf lint
	$(MISE) exec -- buf build -o proto/descriptor.pb

assets:
	python3 tools/gen_assets.py

fmt:
	cd block_core && $(CARGO) fmt --check
	cd block_gba && $(CARGO) fmt --check

clippy:
	cd block_core && $(CARGO) clippy --all-targets -- -D warnings
	cd block_gba && $(CARGO) clippy --release -- -D warnings

test:
	cd block_core && $(CARGO) test

build:
	cd block_gba && $(CARGO) build --release

rom: build
	$(GBAFIX) $(ELF) -t BENTOBLOCK -c ABBE -m 01 -o $(ROM)
	python3 tools/verify_rom_header.py $(ROM)

run: rom
	/Applications/mGBA.app/Contents/MacOS/mGBA $(ROM)

inspect-save:
	python3 tools/inspect_save.py $(SAV)

clean:
	cd block_core && $(CARGO) clean
	cd block_gba && $(CARGO) clean
	rm -f $(ROM) tile-bloom.gba block-blast.gba
