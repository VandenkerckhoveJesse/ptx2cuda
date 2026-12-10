import random
import subprocess
import sys
import tempfile
from pathlib import Path
from pycuda.driver import CompileError

from run_kernel import INCLUDE_DIR, run_kernel

REPO_ROOT = Path(__file__).resolve().parents[2]
DECOMPILER = REPO_ROOT / "target" / "release" / "ptx2cuda"

def build_decompiler():
    build = subprocess.run(
        ["cargo", "build", "--release"],
        cwd=REPO_ROOT,
        capture_output=True,   # keep cargo's output out of the terminal
        text=True,             # give us strings, not bytes
    )
    if build.returncode != 0:
        print(build.stderr)    # only show it when something actually broke
        raise SystemExit("cargo build failed")

def run_emi(iterations: int):
    build_decompiler()
    cudasmith = Path(__file__).resolve().parent / "CUDASmith"
    for i in range(iterations):
        with tempfile.TemporaryDirectory() as tmp:
            seed = random.getrandbits(32)
            print(f"Iteration {i + 1}/{iterations}, seed={seed}", flush=True)
            # generate original kernel with emi block
            original_path = Path(tmp) / "original.cu"
            subprocess.run(
                [
                    str(cudasmith),
                    "--tiny",
                    "--seed", str(seed),
                    "--emi", "1",
                    "--emi_p_leaf", "0",
                    "--emi_p_compound", "0",
                    "--emi_p_lift", "0",
                    "-o", str(original_path),
                ],
                check=True,
            )

            # generate variant kernel
            variant_path = Path(tmp) / "variant.cu"
            subprocess.run(
                [
                    str(cudasmith),
                    "--tiny",
                    "--seed", str(seed),
                    "--emi", "1",
                    "--emi_p_leaf", "100",
                    "--emi_p_compound", "0",
                    "--emi_p_lift", "0",
                    "-o", str(variant_path),
                ],
                check=True,
            )

            # run original and variant and save result
            original_result = run_kernel(original_path)
            variant_result = run_kernel(variant_path)

            # extra check validating no bug exists in nvcc
            if original_result != variant_result:
                raise SystemExit(f"baseline mismatch for seed {seed}: original={original_result}, variant={variant_result}")

            # compile variant to PTX
            compiled_variant_path = Path(tmp) / "compiled_variant.ptx"
            compile = subprocess.run(
                [
                    "nvcc",
                    "-ptx",
                    "-arch", "sm_86",
                    "-I", str(INCLUDE_DIR),
                    "-o", str(compiled_variant_path),
                    str(variant_path),
                ],
                capture_output=True,
                text=True
            )
            if compile.returncode != 0:
                print(compile.stderr)
                raise SystemExit(f"compiling to ptx failed for seed {seed}")

            # decompile compiled variant to CUDA
            decompiled_variant_path = Path(tmp) / "decompiled_variant.cu"
            decompile = subprocess.run(
                [str(DECOMPILER), str(compiled_variant_path), str(decompiled_variant_path)],
                capture_output=True,
                text=True
            )
            if decompile.returncode != 0:
                print(decompile.stderr)
                raise SystemExit(f"decompiler failed for seed {seed}")

            # run decompiled variant, must match the variant it came from
            try:
                decompiled_result = run_kernel(decompiled_variant_path)
            except CompileError as e:
                print(e.stderr)
                print("--- decompiled source ---")
                print(decompiled_variant_path.read_text())
                raise SystemExit(f"decompiled CUDA does not compile for seed {seed}")

            print(
                f"original={original_result}, variant={variant_result}, "
                f"decompiled={decompiled_result}",
                flush=True,
            )
            if decompiled_result != variant_result:
                raise SystemExit(f"decompiler mismatch for seed {seed}: variant={variant_result}, decompiled={decompiled_result}")



if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 run_emi.py ITERATIONS")
    run_emi(int(sys.argv[1]))
