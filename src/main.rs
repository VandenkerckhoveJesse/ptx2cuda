mod ir;
mod lift;
mod cuda;
mod emit;
mod decompile;
mod control_flow;

use std::{env, fs};
// use ptx_parser::parse_ptx;

fn main() -> Result<(), Box<dyn std::error::Error>>  {
    let path = env::args()
        .nth(1)
        .ok_or("usage: ptx2cuda <file.ptx>")?;

    let input_path = std::path::PathBuf::from(path);

    let source = fs::read_to_string(&input_path).map_err(|e| format!("could not read file: {}", e))?;
    // let module = parse_ptx(&source).map_err(|e| format!("could not parse: {}", e))?;

    let mut output_path = input_path.clone();
    output_path.set_extension("cu");

    fs::write(&output_path, "something")?;

    Ok(())
}
