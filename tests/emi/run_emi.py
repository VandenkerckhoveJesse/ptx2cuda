import random
import subprocess
import sys
import tempfile
from pathlib import Path

from run_kernel import run_kernel


def run_emi(iterations: int):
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

            original_result = run_kernel(original_path)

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
            variant_result = run_kernel(variant_path)
            print(f"original={original_result}, variant={variant_result}", flush=True)
            if original_result != variant_result:
                raise AssertionError(
                    f"EMI output mismatch for seed {seed}: "
                    f"original={original_result}, variant={variant_result}"
                )


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 run_emi.py ITERATIONS")
    run_emi(int(sys.argv[1]))
