import json
import sys
import re
from pathlib import Path
import pycuda.autoinit
import pycuda.driver as cuda
import numpy as np
from pycuda.compiler import SourceModule
import subprocess

def run_kernel(path):
    # Read test case and metadata
    source = Path(path).read_text()
    match = re.search("//({.*})", source)
    if match is None:
        raise ValueError("Missing metadata for test case")
    meta = json.loads(match.group(1))

    # Execute kernel
    mod = SourceModule(
        source,
        arch="sm_86",
        options=["-lineinfo"],
        keep=True,
    )
    kernel = mod.get_function(meta["kernel"])
    result = np.zeros(1, dtype=np.uint32)
    kernel(
        np.uint32(meta["input"]),
        cuda.Out(result),
        grid=(1, 1, 1),
        block=(1, 1, 1),
    )

    return int(result[0])


if __name__ == "__main__":
    print(run_kernel(sys.argv[1]))