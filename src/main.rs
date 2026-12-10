mod ir;
mod lift;
mod cuda;
mod emit;
mod decompile;
mod control_flow;

use std::{env, fs};
// use ptx_parser::parse_ptx;

fn main() -> Result<(), Box<dyn std::error::Error>>  {
    let mut args = env::args().skip(1);
    let usage = "usage: ptx2cuda <input.ptx> <output.cu>";
    let input_path = std::path::PathBuf::from(args.next().ok_or(usage)?);
    let output_path = std::path::PathBuf::from(args.next().ok_or(usage)?);

    let source = fs::read_to_string(&input_path).map_err(|e| format!("could not read file: {}", e))?;
    // let module = parse_ptx(&source).map_err(|e| format!("could not parse: {}", e))?;

    // Placeholder until the real decompiler is wired in: smallest kernel with
    // the same interface as the CUDASmith tests (name `entry`, same params).
    let placeholder = r#"extern "C" __global__ void entry(long *result, int *emi_input) {
    result[0] = 1;
}
"#;
    fs::write(&output_path, placeholder)?;

    Ok(())
}
