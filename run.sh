# Initialize an array to hold the optional arguments
args=()

# Check the first argument to the script
if [[ "$1" == "verbose" ]]; then
  # If it's "verbose", add it to our arguments array
  args+=("verbose")
fi

# Run the Rust program, passing the array of arguments.
# If the array is empty, no arguments are passed.
RUSTFLAGS="-Awarnings" cargo r --release -- "${args[@]}"
