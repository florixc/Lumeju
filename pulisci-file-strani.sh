#!/bin/sh
# Cancella i file strani con : nel nome creati per sbaglio e toglili da git
cd ~/Lumeju
git rm --cached "crates/lumeju-common/src/config.rs:197:15" "crates/lumeju-common/src/config.rs:82:10" "crates/lumeju-common/src/config.rs:82:17" "crates/lumeju-common/src/config.rs:82:23" "crates/lumeju-common/src/config.rs:82:30" "crates/lumeju-common/src/config.rs:82:41" "crates/lumeju-common/src/config.rs:83:9" "crates/lumeju-common/src/config.rs:84:1" 2>/dev/null
rm -f "crates/lumeju-common/src/config.rs:197:15" "crates/lumeju-common/src/config.rs:82:"* "crates/lumeju-common/src/config.rs:83:9" "crates/lumeju-common/src/config.rs:84:1"
rm -f README-0.9.10.38.txt README-FIX.txt
echo "fatto"
