#!/usr/bin/env python3
"""Theoretical ceilings for decode / prefill / KV from a small JSON of measured hardware and model sizes.

  python ceiling.py model.json [--achieved-c1 72.5]
  python ceiling.py --measure-host-bw [--model path/to/model.gguf] [--write-calibration path.json]

Measures effective memory copy/streaming bandwidth from llama-bench on disk when requested
(never trust GPU datasheet specs blindly).
"""
import glob, json, os, statistics, subprocess, sys


def decode_ceiling(m, drafts, accept, ctx=0, n=1):
    union = 1 - (1 - m["top_k"] / m["n_experts"]) ** ((drafts + 1) * n) if m.get("experts_gb") else 0
    verify = m["dense_gb"] + m["lm_head_gb"] + m.get("experts_gb", 0) * union
    verify += n * m.get("kv_bytes_per_token", 0) * ctx / 1e9 * (drafts + 1 if m.get("kv_per_verify_row") else 1)
    draft = drafts * n * (m.get("draft_layer_gb", 0) + m.get("draft_head_gb", m["lm_head_gb"]))
    return m["bandwidth_gbs"] / ((verify + draft) / (accept * n)) * n  # aggregate tok/s


def prefill_ceiling(m, L):
    linear = 2 * m["active_params_b"] * 1e9
    attn = 4 * m.get("attn_layers", 0) * m.get("attn_heads", 0) * m.get("head_dim", 0) * (L / 2)
    return m["mfu"] * m["peak_tflops"] * 1e12 / (linear + attn + m.get("extra_flops_per_token", 0))


def find_llama_bench():
    local_app = os.environ.get("LOCALAPPDATA", "")
    dirs = sorted(glob.glob(os.path.join(local_app, "hermes", "tools", "llamacpp-cuda-*")), reverse=True)
    for d in dirs:
        cand = os.path.join(d, "llama-bench.exe")
        if os.path.exists(cand):
            return cand
    return None


def find_calibration_model():
    userprofile = os.environ.get("USERPROFILE", "")
    preferred = [
        os.path.join(userprofile, "llm_local_models", "tier_1_master_dgpu", "lfm3-1-7b-q4-k-m", "LFM3-1.7B-Q4_K_M.gguf"),
        os.path.join(userprofile, "llm_local_models", "tier_1_master_dgpu", "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s", "qwen3.5-4b-agentic-coder-v4.i1-Q4_K_S.gguf"),
    ]
    for p in preferred:
        if os.path.exists(p):
            return p
    return None


def measure_host_bandwidth(model_path=None, write_cal=None):
    bench_bin = find_llama_bench()
    if not bench_bin:
        sys.exit("llama-bench.exe not found under %LOCALAPPDATA%\\hermes\\tools\\llamacpp-cuda-*")
    m_path = model_path or find_calibration_model()
    if not m_path or not os.path.exists(m_path):
        sys.exit("no dense calibration GGUF found; pass --model <path>")

    cmd = [bench_bin, "-m", m_path, "-p", "512", "-n", "64", "-ngl", "99", "-fa", "on", "-ctk", "f16", "-ctv", "q4_0", "-r", "3", "-o", "json"]
    proc = subprocess.run(cmd, cwd=os.path.dirname(bench_bin), capture_output=True, text=True, timeout=180)
    if proc.returncode != 0:
        sys.exit(f"llama-bench failed: {proc.stderr[-400:]}")
    raw = proc.stdout
    items = json.loads(raw[raw.index("["):])

    prefill_tps = None
    decode_tps = None
    model_size_bytes = os.path.getsize(m_path)
    backend = "UNKNOWN"
    for it in items:
        model_size_bytes = int(it.get("model_size") or model_size_bytes)
        backend = it.get("backends") or backend
        if it.get("n_prompt", 0) > 0 and it.get("n_gen", 0) == 0:
            prefill_tps = float(it.get("avg_ts") or 0)
        elif it.get("n_gen", 0) > 0:
            samples = it.get("samples_ts") or []
            decode_tps = float(statistics.median(samples)) if samples else float(it.get("avg_ts") or 0)

    weights_gb = model_size_bytes / 1e9
    eff_bw_gbs = (decode_tps or 0.0) * weights_gb
    out = {
        "model_path": m_path,
        "backend": backend,
        "model_size_gb": round(weights_gb, 3),
        "measured_decode_tps_median": round(decode_tps or 0.0, 2),
        "measured_prefill_512_tps": round(prefill_tps or 0.0, 1),
        "measured_bandwidth_gbs": round(eff_bw_gbs, 2),
        "note": "Effective quantized weight+KV decode bandwidth measured via llama-bench (not datasheet theoretical).",
    }
    if write_cal:
        os.makedirs(os.path.dirname(write_cal) or ".", exist_ok=True)
        with open(write_cal, "w", encoding="utf-8") as f:
            json.dump(out, f, indent=2)
            f.write("\n")
    print(json.dumps(out, indent=2))
    return out


def main(path, achieved_c1=None):
    m = json.load(open(path, encoding="utf-8"))
    print(f"bandwidth {m['bandwidth_gbs']} GB/s, peak {m['peak_tflops']} TFLOPS, MFU {m['mfu']}")
    for n in m.get("concurrency", [1]):
        print(f"\nDecode ceiling, concurrency {n} (aggregate tok/s):")
        print("  drafts accept" + "".join(f"{c // 1024:>8}K" for c in m.get("contexts", [0])))
        for s in m.get("spec", [{"drafts": 0, "accept": 1.0}]):
            row = "".join(f"{decode_ceiling(m, s['drafts'], s['accept'], c, n):9.0f}" for c in m.get("contexts", [0]))
            print(f"  {s['drafts']:>6} {s['accept']:>6}{row}")
    if achieved_c1 is not None:
        base_ceil = decode_ceiling(m, 0, 1.0, m.get("contexts", [0])[0], 1)
        pct = (achieved_c1 / base_ceil * 100.0) if base_ceil > 0 else 0.0
        print(f"\nAchieved c1: {achieved_c1:.2f} tok/s -> {pct:.1f}% of practical ceiling ({base_ceil:.1f} tok/s)")
    print("\nPrefill ceiling (tok/s, practical):")
    for L in m.get("contexts", [4096]):
        print(f"  {L // 1024:>4}K {prefill_ceiling(m, L):8.0f}")
    if m.get("kv_bytes_per_token"):
        print("\nKV: {:.2f} GB per 256K-token stream".format(m["kv_bytes_per_token"] * 262144 / 1e9))


if __name__ == "__main__":
    a = sys.argv[1:]
    if any(flag in a for flag in ("-h", "--help")):
        print(__doc__.strip())
        sys.exit(0)
    if not a:
        sys.exit(__doc__)
    opt = lambda k, d=None: a[a.index(k) + 1] if k in a and a.index(k) + 1 < len(a) else d
    if "--measure-host-bw" in a:
        measure_host_bandwidth(model_path=opt("--model"), write_cal=opt("--write-calibration"))
    else:
        ach = opt("--achieved-c1")
        main(a[0], achieved_c1=float(ach) if ach is not None else None)
