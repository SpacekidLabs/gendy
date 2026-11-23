#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
case "$(uname -s)" in Darwin) ;; *) echo 'This isolated runtime test requires macOS.' >&2; exit 1 ;; esac
mkdir -p target/mts-test
clang++ -std=c++11 -dynamiclib tests/mts_runtime_fixture.cpp -o target/mts-test/libMTS.dylib
cargo test --offline --lib --no-run --message-format=json > target/mts-test/build.json
exe=$(python3 -c 'import json; print(next(x["executable"] for l in open("target/mts-test/build.json") if (x:=json.loads(l)).get("executable") and x.get("profile",{}).get("test")))')
# dyld substitutes only in this new test process. The real runtime is untouched.
DYLD_LIBRARY_PATH="$PWD/target/mts-test" GENDY_MTS_TEST_LIBRARY="$PWD/target/mts-test/libMTS.dylib" "$exe" --ignored --exact tuning::tests::isolated_master_lifecycle_and_live_channel_tuning --nocapture
