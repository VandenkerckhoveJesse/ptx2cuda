import sys
from pathlib import Path

import pycuda.autoinit  # Initializes the CUDA context used by this runner.
import pycuda.driver as cuda
import numpy as np
from pycuda.compiler import SourceModule

INCLUDE_DIR = Path(__file__).resolve().parent / "include"

def run_kernel(path):
    """Compile and execute a one-thread CUDAsmith --tiny EMI kernel."""
    source = Path(path).read_text()

    mod = SourceModule(
        source,
        arch="sm_86",
        no_extern_c=True,
        include_dirs=[str(INCLUDE_DIR)],
        options=["--diag-suppress=940,68,177,69"],
    )

    kernel = mod.get_function("entry")

    result = np.zeros(1, dtype=np.int64)
    # Equal elements keep CUDAsmith's strict '<' EMI guards false.
    emi_input = np.zeros(1024, dtype=np.int32)

    kernel(
        cuda.Out(result),
        cuda.In(emi_input),
        grid=(1, 1, 1),
        block=(1, 1, 1),
    )

    return int(result[0])


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 run_kernel.py CASE.cu")
    print(run_kernel(sys.argv[1]))
