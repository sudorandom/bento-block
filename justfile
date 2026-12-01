rom := "bento-block.gba"
elf := "block_gba/target/thumbv4t-none-eabi/release/block_gba"

# Run core tests and build the verified GBA ROM
all: test rom

# Lint proto/bento/v1/save.proto and rebuild proto/descriptor.pb with buf
proto:
    buf lint
    buf build -o proto/descriptor.pb

# Regenerate Cozy Pastel Retro graphics & 18157 Hz audio assets
assets:
    python3 tools/gen_assets.py

# Check Rust formatting across block_core and block_gba
fmt:
    cd block_core && cargo fmt --check
    cd block_gba && cargo fmt --check

# Run Clippy with warnings denied across both crates
clippy:
    cd block_core && cargo clippy --all-targets -- -D warnings
    cd block_gba && cargo clippy --release -- -D warnings

# Run core game engine + OmniBuf wire conformance unit tests on host
test:
    cd block_core && cargo test

# Build release GBA ELF binary
build:
    cd block_gba && cargo build --release

# Package and verify release GBA ROM (bento-block.gba)
rom: build
    agb-gbafix {{elf}} -p -t BENTOBLOCK -c ABBE -m 01 -o {{rom}}
    python3 tools/verify_rom_header.py {{rom}}

# Build ROM and launch in mGBA
run: rom
    /Applications/mGBA.app/Contents/MacOS/mGBA {{rom}}

# Inspect a GBA .sav file as JSON via the omnibuf CLI
inspect-save sav="bento-block.sav":
    python3 tools/inspect_save.py {{sav}}

# Clean build artifacts and generated ROMs
clean:
    cd block_core && cargo clean
    cd block_gba && cargo clean
    rm -f {{rom}} tile-bloom.gba block-blast.gba
