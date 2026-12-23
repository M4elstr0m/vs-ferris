# Recipes call cargo and dotnet directly so that they work on Linux, macOS and Windows.
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

vsferris := "cargo run --quiet --package vsferris-cli --"

# List the recipes
default:
    @just --list

# Everything that must pass before merging (there is no CI)
check: fmt-check lint test bindings

examples := "--mod examples/conch --mod examples/borrowck --mod examples/ferris --mod examples/bugtracker --mod examples/pincer --mod examples/clientcheck --mod crates/vsferris-cli/tests/features"

# Format the code
fmt:
    cargo fmt --all

# Fail if the code is not formatted
fmt-check:
    cargo fmt --all --check

# Lint for this machine and for the mod target
lint:
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy --target wasm32-wasip1 --package vsferris --package pincer --package smoke --package bench --package tour --package conch --package borrowck --package ferris --package bugtracker --package clientcheck --package features -- -D warnings
    cargo check --target wasm32-wasip1 --package vsferris --no-default-features

# Type check the tool for Windows and macOS (needs `rustup target add` for both)
cross:
    cargo clippy --target x86_64-pc-windows-gnu --package vsferris-cli -- -D warnings
    cargo clippy --target x86_64-apple-darwin --package vsferris-cli -- -D warnings

# Unit tests and the translator's differential test (no game needed)
test:
    cargo test --workspace

# Record the names of new game signatures, so that later updates keep them (needs the game)
names $VSFERRIS_RECORD_NAMES="1":
    cargo test --package vsferris --test names

# Build every binding and override the API offers, one at a time (needs the game, a few minutes)
bindings:
    cargo test --package vsferris-cli --release -- --ignored every_ --test-threads=1

# Run the test mods on a real dedicated server (needs the game, a few minutes)
smoke: examples-test
    cargo test --package vsferris-cli --test server -- --ignored --nocapture
    cargo test --package vsferris-cli --test update -- --ignored

# Run the example mods' own tests inside the game, headless
examples-test:
    {{ vsferris }} test {{ examples }}

# Open the game on the client self-check, in a world named vsferris-check (opens a window)
client-check:
    {{ vsferris }} play examples/clientcheck --world vsferris-check

# Check that this machine can build mods
doctor:
    {{ vsferris }} doctor

# The variable makes .NET optimise hot code at once, as a server that has settled has done.
# Time calls between Rust and the game on a local server, which then stops (needs the game)
bench $DOTNET_TC_CallCountingDelayMs="0":
    {{ vsferris }} serve --once examples/bench --port 42498 --data-path target/vsferris-bench

# Generate the API reference in target/doc
docs:
    cargo doc --no-deps --package vsferris --package vsferris-translate

# Generate the API reference and open it in a browser
docs-open:
    cargo doc --no-deps --package vsferris --open

# Build the website into target/site-out (needs the game and `cargo install mdbook`)
site:
    python3 site/build.py

# Build the website and put it in the gh-pages worktree at target/site
site-publish:
    python3 site/build.py --publish

# Install the vsferris command on this machine
install-cli:
    cargo install --path crates/vsferris-cli

# Build the release packages into dist; --draft or --publish also releases (docs/release.md)
release version *options:
    python3 scripts/release.py {{ version }} {{ options }}

# Create a new mod project
new path:
    {{ vsferris }} new "{{ path }}"

# Make a folder a mod project, keeping what is in it
init path:
    {{ vsferris }} init "{{ path }}"

# Build a mod into its dist folder
build path="examples/pincer":
    {{ vsferris }} build "{{ path }}"

# Build a mod and copy it into the game's Mods folder
install path="examples/pincer":
    {{ vsferris }} install "{{ path }}"

# Run a mod on a throwaway local server, restarting it when the mod changes
serve path="examples/pincer":
    {{ vsferris }} serve "{{ path }}"
