#!/bin/bash

# exit immediately if a command exits with a non-zero status.
set -e

# ensure the paperc executable is built
echo "building paperc executable..."
RUSTFLAGS="-Awarnings" cargo build --release

# check if the build was successful
# if [ ! -f ".target/release/paperc" ]; then
#   echo "error: paperc executable not found after build."
#   exit 1
# fi

# --- SOLUTION ---
# The script now simply forwards all of its arguments ("$@") directly
# to the Rust executable. The Rust application is now fully responsible
# for parsing its own arguments, which is a more robust design.
# echo "running paperc..."
./target/release/paperc "$@"

