#!/bin/sh
# push-eseguibili.sh - solo mette tutti gli eseguibili in target/ e li pusha
set -e
cd ~/Lumeju
cargo build --release
for bin in target/release/lumeju-*; do
  case "$bin" in
    *.d) continue ;;
    *) git add -f "$bin" ;;
  esac
done
git commit -m "Aggiungi eseguibili precompilati x86_64 in target/" || true
git push
