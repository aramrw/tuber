#!/bin/bash

# A script to create a clean, text-based snapshot of a project for AI analysis.
# It shows the directory tree and then the content of relevant files.

# --- 1. Display the Project Structure ---
# Use `tree` to show a clean directory structure.
# The -I flag ignores patterns. We exclude build artifacts and lock files.
echo "--- PROJECT STRUCTURE ---"
tree -I "target|*.lock|*.log|debug|release"
echo -e "\n\n"


# --- 2. Display the File Contents ---
# Find all relevant source files and print their content with a clear header.
echo "--- FILE CONTENTS ---"
find . -path ./target -prune -o -type f \( \
  -name "*.rs" -o \
  -name "*.toml" -o \
  -name "*.p" -o \
  -name "*.sh" -o \
  -name "README.md" -o \
  -name "main.p" \
\) -print0 | while IFS= read -r -d $'\0' file; do
  # Print a clear, machine-readable header for each file
  echo "--- FILE: $file ---"
  # Print the file content
  cat "$file"
  # Print a footer and a couple of newlines for readability
  echo -e "---\n\n"
done
