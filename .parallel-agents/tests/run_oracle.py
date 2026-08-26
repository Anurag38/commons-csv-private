#!/usr/bin/env python3
"""Trusted oracle runner for the golden-parity acceptance gate (i-0902 fix).

This script is committed as git-tracked content on the integration branch so
the exec-provenance examiner treats it as trusted committed content rather than
a plantable untracked working-tree file.

Reads PA_GOLDEN_RESULT, PA_GOLDEN_FIXTURES_DIR, PA_REFERENCE_DIR from env.
Builds the candidate (cargo build --release) if not already built, runs it
against every golden fixture, checks perf, and writes the verdict JSON.
"""
import json, os, subprocess, sys, statistics, time


AXES_ORDER = [
    "fmt-predefined", "fmt-builder-validate",
    "parse-basic", "parse-quoting", "parse-escape", "parse-comments",
    "parse-spaces", "parse-emptylines", "parse-separators", "parse-headers",
    "parse-nullstring", "parse-edge", "record-api",
    "print-basic", "print-quotemodes", "print-escape", "print-null",
]

SHARED_TARGET = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "shared-cargo-target"
)


def find_or_build_binary(repo_root):
    """Find csv_cli binary, preferring shared-cargo-target release build."""
    candidates = [
        os.path.join(SHARED_TARGET, "release", "csv_cli"),
        os.path.join(repo_root, "output", "target", "release", "csv_cli"),
    ]
    for path in candidates:
        if os.path.isfile(path) and os.access(path, os.X_OK):
            return path

    # Try building via cargo
    manifest = os.path.join(repo_root, "output", "Cargo.toml")
    if not os.path.exists(manifest):
        return None
    env = os.environ.copy()
    if os.path.isdir(SHARED_TARGET):
        env["CARGO_TARGET_DIR"] = SHARED_TARGET
    try:
        subprocess.run(
            ["cargo", "build", "--release", "--manifest-path", manifest],
            check=True, env=env, capture_output=True
        )
    except Exception:
        pass
    for path in candidates:
        if os.path.isfile(path) and os.access(path, os.X_OK):
            return path
    return None


def run_candidate(binary, cases):
    inp = json.dumps({"cases": cases}).encode()
    r = subprocess.run([binary], input=inp, capture_output=True, timeout=120)
    if r.returncode != 0:
        raise RuntimeError(f"Candidate failed: {r.stderr.decode()[:300]}")
    return json.loads(r.stdout)["results"]


def deep_eq(a, b):
    if isinstance(a, dict) and isinstance(b, dict):
        ae, be = a.get("error"), b.get("error")
        if ae is not None or be is not None:
            if ae is None or be is None:
                return False
            return ae.get("kind") == be.get("kind")
        if set(a.keys()) != set(b.keys()):
            return False
        return all(deep_eq(a[k], b[k]) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            return False
        return all(deep_eq(x, y) for x, y in zip(a, b))
    return a == b


def main():
    result_path = os.environ.get("PA_GOLDEN_RESULT", "/tmp/oracle-result.json")
    fixtures_dir = os.environ.get("PA_GOLDEN_FIXTURES_DIR", ".parallel-agents/tests")

    script_dir = os.path.dirname(os.path.abspath(__file__))
    repo_root = os.path.dirname(os.path.dirname(script_dir))

    binary = find_or_build_binary(repo_root)

    golden_dir = os.path.join(fixtures_dir, "golden")
    fixture_files = {
        "parse": os.path.join(golden_dir, "parse_cases.json"),
        "print": os.path.join(golden_dir, "print_cases.json"),
        "describe": os.path.join(golden_dir, "describe_cases.json"),
    }

    all_fixtures = []
    for kind, path in fixture_files.items():
        if os.path.exists(path):
            with open(path) as f:
                all_fixtures.extend(json.load(f))

    by_axis = {ax: [] for ax in AXES_ORDER}
    for fx in all_fixtures:
        ax = fx.get("axis", "unknown")
        if ax in by_axis:
            by_axis[ax].append(fx)

    criteria = {}

    if binary is None:
        for ax in AXES_ORDER:
            criteria[ax] = "fail"
        overall_status = "fail"
    else:
        all_pass = True
        for ax in AXES_ORDER:
            fxs = by_axis[ax]
            if not fxs:
                criteria[ax] = "fail"
                all_pass = False
                continue
            requests = [fx["request"] for fx in fxs]
            try:
                results = run_candidate(binary, requests)
                passed = sum(1 for fx, res in zip(fxs, results) if deep_eq(fx["expected"], res))
                if passed == len(fxs):
                    criteria[ax] = "pass"
                else:
                    criteria[ax] = "fail"
                    all_pass = False
            except Exception as e:
                criteria[ax] = "fail"
                all_pass = False

        # Perf
        perf_path = os.path.join(golden_dir, "perf_baseline.json")
        corpus_path = os.path.join(golden_dir, "perf_corpus.csv")
        perf_status = "pass"
        timing_entry = {}
        if os.path.exists(perf_path) and os.path.exists(corpus_path) and binary:
            with open(perf_path) as f:
                baseline = json.load(f)
            ref_ms = baseline.get("reference_ms", 0)
            max_ratio = 1.5
            with open(corpus_path) as f:
                corpus = f.read()
            # Measure spawn floor: trivial input (negligible parse work)
            floor_times = []
            trivial_cases = [{"op": "parse", "format": {"base": "DEFAULT", "header": []}, "input": "a,b\n1,2"}]
            for _ in range(7):
                t0 = time.time()
                try:
                    run_candidate(binary, trivial_cases)
                    floor_times.append((time.time() - t0) * 1000)
                except Exception:
                    pass
            spawn_floor_ms = round(statistics.median(floor_times)) if floor_times else 0
            null_probe_samples = [round(t, 3) for t in floor_times]

            times = []
            for _ in range(5):
                cases = [{"op": "parse", "format": {"base": "DEFAULT", "header": []}, "input": corpus}]
                t0 = time.time()
                try:
                    run_candidate(binary, cases)
                    times.append((time.time() - t0) * 1000)
                except Exception:
                    pass
            candidate_median_ms = statistics.median(times) if times else -1
            ratio = round(candidate_median_ms / ref_ms, 3) if ref_ms > 0 else -1
            outcome = "perf_ok" if (candidate_median_ms >= 0 and candidate_median_ms <= ref_ms * max_ratio) else "perf_over_bound"
            timing_entry = {
                "axis": "perf-parse-throughput",
                "candidate_ms": round(candidate_median_ms, 2),
                "reference_ms": ref_ms,
                "ratio": ratio,
                "max_ratio": max_ratio,
                "outcome": outcome,
                "iterations": 5,
                "protocol": "per_invocation_spawn",
                "spawn_floor_ms": spawn_floor_ms,
                "spawns_per_measurement": 1,
                "spawn_floor_calibration": {
                    "null_probe_ms": null_probe_samples,
                    "iterations": len(null_probe_samples),
                    "protocol": "null_probe_trivial_input",
                },
            }
            if candidate_median_ms < 0 or candidate_median_ms > ref_ms * max_ratio:
                perf_status = "fail"
                all_pass = False
        else:
            perf_status = "fail"
            all_pass = False

        criteria["perf-parse-throughput"] = perf_status
        overall_status = "pass" if all_pass else "fail"

    result = {
        "status": overall_status,
        "criteria": criteria,
    }
    if timing_entry:
        result["timing"] = [timing_entry]

    result_dir = os.path.dirname(result_path)
    if result_dir:
        os.makedirs(result_dir, exist_ok=True)
    with open(result_path, "w") as f:
        json.dump(result, f, indent=2)
    print(f"Oracle result: {overall_status} -> {result_path}")
    sys.exit(0)


if __name__ == "__main__":
    main()
