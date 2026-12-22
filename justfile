# Recipes call cargo and dotnet directly so that they work on Linux, macOS and Windows.
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

vsferris := "cargo run --quiet --package vsferris-cli --"

# List the recipes
default:
    @just --list

# Everything that must pass before merging (there is no CI)
check: fmt-check lint test bindings

# Format the code
fmt:
    cargo fmt --all

# Fail if the code is not formatted
fmt-check:
    cargo fmt --all --check

# Lint for this machine and for the mod target
lint:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy --target wasm32-wasip1 --package vsferris --package sting --package smoke --package bench --package tour -- -D warnings

# Unit tests and the translator's differential test (no game needed)
test:
    cargo test --workspace

# Build every binding and override the API offers, one at a time (needs the game, a few minutes)
bindings:
    cargo test --package vsferris-cli --release -- --ignored every_ --test-threads=1

# Run the test mods on a real dedicated server (needs the game, about a minute)
smoke:
    cargo test --package vsferris-cli --test server -- --ignored --nocapture

# The variable makes .NET optimise hot code at once, as a server that has settled has done.
# Time calls between Rust and the game on a local server, which then stops (needs the game)
bench $DOTNET_TC_CallCountingDelayMs="0":
    {{ vsferris }} server examples/bench --port 42498 --data-path target/vsferris-bench

# Generate the API reference in target/doc
docs:
    cargo doc --no-deps --package vsferris --package vsferris-translate

# Generate the API reference and open it in a browser
docs-open:
    cargo doc --no-deps --package vsferris --open

# Install the vsferris command on this machine
install-cli:
    cargo install --path crates/vsferris-cli

# Create a new mod project
new path:
    {{ vsferris }} new "{{ path }}"

# Make a folder a mod project, keeping what is in it
init path:
    {{ vsferris }} init "{{ path }}"

# Build a mod into its dist folder
build path="examples/sting":
    {{ vsferris }} build "{{ path }}"

# Build a mod and copy it into the game's Mods folder
install path="examples/sting":
    {{ vsferris }} install "{{ path }}"

# Run a mod on a throwaway local server
server path="examples/sting":
    {{ vsferris }} server "{{ path }}"
