//! Read-only shader inspection; never executes or claims validation.
#[path="../src/shader_container.rs"]
mod shader_container;
use std::io::Read;
fn main(){
    if let Err(e)=run(){eprintln!("Shader inspection refused: {e}");std::process::exit(1);}
}
fn run()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);
    let path=args.next().ok_or("usage: shader-inspect FILE")?;
    if args.next().is_some(){return Err("usage: shader-inspect FILE".into());}
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    if !file.metadata().map_err(|e|e.to_string())?.is_file(){return Err("regular file required".into());}
    let mut bytes=Vec::new();
    file.take(shader_container::MAX_BYTES as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    let container=shader_container::Container::parse(&bytes).map_err(|e|format!("{e:?}"))?;
    let program=container.program().map_err(|e|format!("{e:?}"))?;
    for part in container.parts(){println!("part={} bytes={}",String::from_utf8_lossy(&part.kind),part.data.len());}
    println!("encoding={:?} stage={} shader_model={}.{} payload_bytes={}",program.encoding,program.stage,program.major,program.minor,program.payload.len());
    println!("Structural inspection only; authenticity, instructions and executable semantics are unverified.");
    Ok(())
}
