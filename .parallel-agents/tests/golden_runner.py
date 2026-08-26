#!/usr/bin/env python3
"""Golden fixture runner for csv_cli candidate vs Java reference expected outputs."""
import json, os, subprocess, sys, statistics, time

def find_binary(candidate_bin_dir, repo_root):
    """Find csv_cli binary, prefer release build."""
    release_hit = None
    any_hit = None
    for search_root in [candidate_bin_dir, os.path.join(repo_root, "output", "target")]:
        if not search_root or not os.path.isdir(search_root):
            continue
        for root, dirs, files in os.walk(search_root):
            for f in files:
                if f in ("csv_cli", "csv_cli.exe"):
                    path = os.path.join(root, f)
                    if "release" in path and release_hit is None:
                        release_hit = path
                    if any_hit is None:
                        any_hit = path
    if release_hit:
        return release_hit
    if any_hit:
        return any_hit
    # Try building
    manifest = os.path.join(repo_root, "output", "Cargo.toml")
    if os.path.exists(manifest):
        try:
            subprocess.run(["cargo", "build", "--release", "--manifest-path", manifest], check=True)
            built = os.path.join(repo_root, "output", "target", "release", "csv_cli")
            if os.path.exists(built):
                return built
        except Exception:
            pass
    return None

def run_candidate(binary, cases):
    inp = json.dumps({"cases": cases}).encode()
    r = subprocess.run([binary], input=inp, capture_output=True, timeout=120)
    if r.returncode != 0:
        raise RuntimeError(f"Candidate failed: {r.stderr.decode()[:200]}")
    return json.loads(r.stdout)["results"]

def deep_eq(a, b):
    """Deep equality for JSON values, with special error-kind handling."""
    if isinstance(a, dict) and isinstance(b, dict):
        ae, be = a.get("error"), b.get("error")
        # If either has a non-null error key, compare by error kind only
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
    golden_result_path = os.environ.get("PA_GOLDEN_RESULT", "/tmp/golden-result.json")
    fixtures_dir = os.environ.get("PA_GOLDEN_FIXTURES_DIR", ".parallel-agents/tests")
    candidate_bin_dir = os.environ.get("PA_CANDIDATE_BIN_DIR", "")

    script_dir = os.path.dirname(os.path.abspath(__file__))
    repo_root = os.path.dirname(os.path.dirname(script_dir))

    binary = None
    for sd in [candidate_bin_dir, os.path.join(repo_root, "output", "target")]:
        if sd and os.path.isdir(sd):
            binary = find_binary(sd, repo_root)
            if binary:
                break
    if not binary:
        binary = find_binary(os.path.join(repo_root, "output", "target"), repo_root)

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

    axes_order = [
        "fmt-predefined", "fmt-builder-validate",
        "parse-basic", "parse-quoting", "parse-escape", "parse-comments",
        "parse-spaces", "parse-emptylines", "parse-separators", "parse-headers",
        "parse-nullstring", "parse-edge", "record-api",
        "print-basic", "print-quotemodes", "print-escape", "print-null",
    ]

    by_axis = {ax: [] for ax in axes_order}
    for fx in all_fixtures:
        ax = fx.get("axis", "unknown")
        if ax in by_axis:
            by_axis[ax].append(fx)

    criteria = []

    if binary is None:
        for ax in axes_order:
            fxs = by_axis[ax]
            criteria.append({"name": ax, "status": "fail", "detail": f"0/{len(fxs)} (no binary)"})
    else:
        for ax in axes_order:
            fxs = by_axis[ax]
            if not fxs:
                criteria.append({"name": ax, "status": "fail", "detail": "0/0 (no fixtures)"})
                continue
            requests = [fx["request"] for fx in fxs]
            try:
                results = run_candidate(binary, requests)
                passed = sum(1 for fx, res in zip(fxs, results) if deep_eq(fx["expected"], res))
                status = "pass" if passed == len(fxs) else "fail"
                criteria.append({"name": ax, "status": status, "detail": f"{passed}/{len(fxs)}"})
            except Exception as e:
                criteria.append({"name": ax, "status": "fail", "detail": f"0/{len(fxs)} (error: {str(e)[:80]})"})

    # Perf timing
    perf_path = os.path.join(golden_dir, "perf_baseline.json")
    corpus_path = os.path.join(golden_dir, "perf_corpus.csv")
    timing = []
    if os.path.exists(perf_path) and os.path.exists(corpus_path) and binary:
        with open(perf_path) as f:
            baseline = json.load(f)
        ref_ms = baseline.get("reference_ms", 0)
        with open(corpus_path) as f:
            corpus = f.read()
        ITERS = 3
        times = []
        for _ in range(ITERS):
            cases = [{"op": "parse", "format": {"base": "DEFAULT", "header": []}, "input": corpus}]
            t0 = time.time()
            try:
                run_candidate(binary, cases)
                times.append((time.time() - t0) * 1000)
            except Exception:
                pass
        candidate_ms = statistics.median(times) if times else -1
        timing.append({
            "axis": "parse.throughput",
            "reference_ms": ref_ms,
            "candidate_ms": round(candidate_ms, 2),
            "spawn_floor_ms": 0,
            "process_model": "amortized",
            "iterations": ITERS,
        })
    else:
        timing.append({
            "axis": "parse.throughput",
            "reference_ms": 0,
            "candidate_ms": -1,
            "spawn_floor_ms": 0,
            "process_model": "amortized",
            "iterations": 0,
        })

    overall = "pass" if all(c["status"] == "pass" for c in criteria) else "fail"
    result = {"status": overall, "criteria": criteria, "timing": timing}

    result_dir = os.path.dirname(golden_result_path)
    if result_dir:
        os.makedirs(result_dir, exist_ok=True)
    with open(golden_result_path, "w") as f:
        json.dump(result, f, indent=2)
    print(f"Golden result written to {golden_result_path}: {overall}")
    sys.exit(0)

if __name__ == "__main__":
    main()
