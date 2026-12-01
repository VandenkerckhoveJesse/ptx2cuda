import json
import sys
import re
from pathlib import Path

import pycuda.autoinit
import pycuda.driver as cuda
import numpy as np
from pycuda.compiler import SourceModule

import subprocess

# Run original with profiling

profiled = subprocess.run(
    [
        "ncu",
        "-f",
        "--metrics", "thread_inst_executed_true",
        "--export", "original.ncu-rep",
        sys.executable,
        str(Path(__file__).resolve().with_name("run_kernel.py")),
        str(Path(sys.argv[1]).resolve()),
    ],
    check=True,
    text=True,
)

report = subprocess.run(
    [
        "ncu",
        "--import", "original.ncu-rep",
        "--page", "source",
        "--print-source", "cuda,sass",
        "--csv",
    ],
    check=True,
    capture_output=True,
    text=True,
)

print(report.stdout)

# Create EMI mutated by removing random unexecuted line

# Compile EMI mutated using nvcc

# Decompile EMI mutated using ptx2cuda decompiler

# Execute decompiled EMI mutated & save result

# Compare two results, should be equal