#!/usr/bin/env bash
# Planner feedback signal: build candidate + differential-diff against the Java reference.
# Not the gate (the gate runs golden.json/run_golden.py); this is quick human-facing signal.
set -u
ROOT=/ramdisk/1
OUT=$ROOT/output
REF=$ROOT/refbuild/ref.sh
CARGO_TARGET_DIR="$ROOT/.parallel-agents/shared-cargo-target"
export CARGO_TARGET_DIR
TS=$(date +%Y%m%d_%H%M%S)
RESULTS="$ROOT/.parallel-agents/test-results/${TS}.json"

echo "== building candidate =="
if ! cargo build --release --manifest-path "$OUT/Cargo.toml" 2>build.err; then
  echo "BUILD FAILED"; tail -30 build.err
  echo "{\"ts\":\"$TS\",\"build\":\"fail\"}" > "$RESULTS"; exit 1
fi
CLI="$CARGO_TARGET_DIR/release/csvcli"
[ -x "$CLI" ] || CLI="$OUT/target/release/csvcli"
echo "candidate: $CLI"

pass=0; fail=0; declare -a fails
# case: op|flags(space-sep, use ~ for none)|input(printf-escaped)
run_case(){
  local name="$1" op="$2" flags="$3" input="$4"
  local ex ac
  ex=$(printf "$input" | $REF $op $flags 2>/dev/null)
  ac=$(printf "$input" | "$CLI" $op $flags 2>/dev/null)
  if [ "$ex" == "$ac" ]; then pass=$((pass+1));
  else fail=$((fail+1)); fails+=("$name");
    echo "FAIL $name"; echo "  ref: $ex"; echo "  cand: $ac"; fi
}

# parse axis
run_case parse-basic      parse "~"                   'a,b,c\n"x,y",z\n'
run_case parse-multiline  parse "--comment #"         '# c\na,"b\nc",d\n\ne,f\n'
run_case parse-tdf        parse "--format TDF"        'a\tb\t c \n'
run_case parse-mysql      parse "--format MYSQL"      'a\tb\\tc\n'
run_case parse-crlf       parse "~"                   'a,b\r\nc,d\r\n'
run_case parse-emptyline  parse "--no-ignore-empty-lines" 'a,b\n\nc,d\n'
run_case parse-trailquote parse "--trailing-data"     'a,"b"x,c\n'
# print axis
printf '[["a","b,c"],["d","e\\"f"],["g",null]]' > /tmp/rec1.json
[ "$(cat /tmp/rec1.json | $REF print)" == "$(cat /tmp/rec1.json | "$CLI" print)" ] && pass=$((pass+1)) || { fail=$((fail+1)); fails+=(print-default); echo "FAIL print-default"; }
[ "$(cat /tmp/rec1.json | $REF print --format MYSQL)" == "$(cat /tmp/rec1.json | "$CLI" print --format MYSQL)" ] && pass=$((pass+1)) || { fail=$((fail+1)); fails+=(print-mysql); echo "FAIL print-mysql"; }
[ "$(cat /tmp/rec1.json | $REF print --quote-mode ALL)" == "$(cat /tmp/rec1.json | "$CLI" print --quote-mode ALL)" ] && pass=$((pass+1)) || { fail=$((fail+1)); fails+=(print-all); echo "FAIL print-all"; }
# format axis
printf '[["a","b,c","d e"]]' > /tmp/rec2.json
[ "$(cat /tmp/rec2.json | $REF format)" == "$(cat /tmp/rec2.json | "$CLI" format)" ] && pass=$((pass+1)) || { fail=$((fail+1)); fails+=(format-1); echo "FAIL format-1"; }

echo "== summary: pass=$pass fail=$fail =="
printf '{"ts":"%s","build":"ok","pass":%d,"fail":%d,"failed":"%s"}\n' "$TS" "$pass" "$fail" "${fails[*]:-}" > "$RESULTS"
[ "$fail" -eq 0 ]
