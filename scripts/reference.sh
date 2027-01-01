#!/bin/bash
# Grow small soups with the original C++ code and print their fingerprints, for
# crates/eigenlife/tests/reference.rs.
#
#   scripts/reference.sh <a checkout of github.com/paradigms-of-intelligence/cubff>
#
# Needs clang++ and brotli. Takes under a minute.
set -e
src=$(cd "$1" && pwd)
work=$(mktemp -d)
brotli=${BROTLI:-$(brew --prefix brotli 2>/dev/null || echo /usr)}
flags="-std=c++17 -O3 -w -I$brotli/include"
cd "$work"
for lang in "$src"/*.cu; do clang++ -c $flags -I"$src" -xc++ "$lang" -o "$(basename "$lang" .cu).o"; done
clang++ $flags "$src"/main.cc "$src"/common.cc ./*.o -L"$brotli/lib" -lbrotlienc -lbrotlicommon -o main
python3 "$src"/make_2d_pattern.py 64 32 > grid

# Copies itself, mirrored, onto its partner.
replicator="[{.>]$(printf '+%.0s' {1..54})]>.{["

# <label> <options>: the soup after 65 epochs, hashed with FNV-1a.
grow() {
  label=$1; shift
  rm -rf out; mkdir out
  ./main --num 2048 --max_epochs 65 --print_interval 64 --save_interval 64 --checkpoint_dir out --disable_output --log out/log "$@" > /dev/null
  python3 - "$label" <<'PY'
import sys
soup = open('out/0000000064.dat', 'rb').read()[24:]
h = 0xcbf29ce484222325
for b in soup:
    h = ((h ^ b) * 0x100000001b3) & (2**64 - 1)
print(f'{sys.argv[1]:<28} 0x{h:016x}')
PY
}
for lang in "$src"/*.cu; do
  name=$(basename "$lang" .cu)
  grow "$name" --lang "$name" --seed 10248
  grow "$name, grid" --lang "$name" --seed 10248 --interaction_pattern grid
done
grow "bff_noheads, planted" --lang bff_noheads --seed 22 --initial_program "$replicator" --eval_selfrep
echo "  replicators in it: $(sed -n 's/^65,.*,//p' out/log)"
rm -rf "$work"
