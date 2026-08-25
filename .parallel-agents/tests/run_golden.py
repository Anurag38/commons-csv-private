#!/usr/bin/env python3
"""Golden test runner for csvcli (Java→Rust port of Apache Commons CSV).
Invoked by the spec_complete gate. Writes $PA_GOLDEN_RESULT as {status, criteria}.
"""
import json
import os
import subprocess
import sys

PA_GOLDEN_RESULT = os.environ.get("PA_GOLDEN_RESULT", ".parallel-agents/tests/golden-result.json")
PA_GOLDEN_FIXTURES_DIR = os.environ.get("PA_GOLDEN_FIXTURES_DIR", ".parallel-agents/tests")
CARGO_TARGET_DIR = os.environ.get("CARGO_TARGET_DIR", "")

CORPUS_PATH = os.path.join(PA_GOLDEN_FIXTURES_DIR, "golden", "corpus.json")
OUTPUT_MANIFEST = "output/Cargo.toml"

# --- locate / build candidate ---

def find_candidate():
    """Return path to csvcli binary, building if needed. Returns (path, error_str)."""
    # Determine target dir
    if CARGO_TARGET_DIR:
        target_dir = CARGO_TARGET_DIR
    else:
        # Try to ask cargo
        try:
            meta = subprocess.run(
                ["cargo", "metadata", "--no-deps", "--format-version=1",
                 "--manifest-path", OUTPUT_MANIFEST],
                capture_output=True, text=True, timeout=30
            )
            if meta.returncode == 0:
                md = json.loads(meta.stdout)
                target_dir = md.get("target_directory", "output/target")
            else:
                target_dir = "output/target"
        except Exception:
            target_dir = "output/target"

    binary = os.path.join(target_dir, "release", "csvcli")

    if not os.path.exists(binary):
        # Try to build
        env = os.environ.copy()
        if CARGO_TARGET_DIR:
            env["CARGO_TARGET_DIR"] = CARGO_TARGET_DIR
        result = subprocess.run(
            ["cargo", "build", "--release", "--manifest-path", OUTPUT_MANIFEST],
            capture_output=True, text=True, timeout=300, env=env
        )
        if result.returncode != 0:
            return None, f"cargo build failed (rc={result.returncode}):\n{result.stderr[:2000]}"

    if not os.path.exists(binary):
        return None, f"binary not found at {binary} after build"
    return binary, None


# --- run a single case ---

def run_case(binary, case):
    """Run csvcli for one fixture case. Returns (actual_stdout, error_str)."""
    cmd = [binary, case["op"]] + case.get("flags", [])
    stdin_bytes = case.get("input", "").encode("utf-8", errors="surrogateescape")
    try:
        result = subprocess.run(
            cmd,
            input=stdin_bytes,
            capture_output=True,
            timeout=15
        )
        stdout = result.stdout.decode("utf-8", errors="replace")
        return stdout, None
    except subprocess.TimeoutExpired:
        return None, "timeout"
    except Exception as e:
        return None, str(e)


# --- main ---

def main():
    # Load corpus
    try:
        with open(CORPUS_PATH) as f:
            corpus = json.load(f)
    except Exception as e:
        result = {
            "status": "fail",
            "criteria": [{"name": "corpus-load", "status": "fail",
                          "detail": f"Cannot load corpus: {e}"}]
        }
        write_result(result)
        return

    # Locate / build candidate
    binary, build_err = find_candidate()
    if build_err:
        result = {
            "status": "fail",
            "criteria": [{"name": "build", "status": "fail", "detail": build_err}]
        }
        write_result(result)
        print(f"FAIL: {build_err}", file=sys.stderr)
        return

    print(f"Using binary: {binary}")

    # Run cases grouped by axis
    by_axis = {}
    for case in corpus:
        axis = case.get("axis", "unknown")
        by_axis.setdefault(axis, []).append(case)

    criteria = []
    all_pass = True

    for axis, cases in sorted(by_axis.items()):
        passed = 0
        first_mismatch = None
        for case in cases:
            actual, err = run_case(binary, case)
            expected = case.get("expected", "")
            if err:
                if first_mismatch is None:
                    first_mismatch = f"case '{case['name']}': run error: {err}"
                continue
            if actual == expected:
                passed += 1
            else:
                if first_mismatch is None:
                    exp_snip = repr(expected[:120])
                    act_snip = repr(actual[:120])
                    first_mismatch = (
                        f"case '{case['name']}': "
                        f"expected {exp_snip} got {act_snip}"
                    )

        total = len(cases)
        axis_pass = passed == total
        if not axis_pass:
            all_pass = False

        detail = f"{passed}/{total} cases matched"
        if first_mismatch:
            detail += f"; first mismatch: {first_mismatch}"

        criteria.append({
            "name": axis,
            "status": "pass" if axis_pass else "fail",
            "detail": detail
        })
        status_str = "PASS" if axis_pass else "FAIL"
        print(f"  [{status_str}] {axis}: {detail}")

    overall = "pass" if all_pass else "fail"
    result = {"status": overall, "criteria": criteria}
    write_result(result)
    print(f"\nOverall: {overall.upper()}")


def write_result(result):
    os.makedirs(os.path.dirname(PA_GOLDEN_RESULT) if os.path.dirname(PA_GOLDEN_RESULT) else ".", exist_ok=True)
    with open(PA_GOLDEN_RESULT, "w") as f:
        json.dump(result, f, indent=2)
    print(f"Result written to {PA_GOLDEN_RESULT}")


if __name__ == "__main__":
    main()
