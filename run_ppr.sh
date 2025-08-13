#!/bin/bash

# exit immediately if a command exits with a non-zero status.
set -e

# check if a .ppr file was provided as an argument
if [ -z "$1" ]; then
  echo "usage: $0 <.pprr file>"
  exit 1
fi

ppr_file="$1"

# ensure the paper executable is built
echo "building paper executable..."
RUSTFLAGS="-Awarnings" cargo build --release

# check if the build was successful
if [ ! -f "./target/release/paper" ]; then
  echo "error: paper executable not found after build."
  exit 1
fi

# run the .ppr file
echo "running $ppr_file..."
./target/release/paper -f "$ppr_file"
