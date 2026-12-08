//! Hosted, read-only audit of upstream Windows x64 Chromium executables against
//! the exact sysVoid PE loader/parser currently in the tree. Never runs PE code.
#[path="../src/pe.rs"] mod pe;
#[path="../src/pe_imports.rs"] mod pe_imports;
use std::{fs::{self,File},io::Read,path::Path};
const LIMIT:u64=512*1024*1024;

fn inspect(data:&[u8],dll:bool)->Result<(),String>{
    let strict=if dll{pe::Image::inspect_dll(data)}else{pe::Image::parse(data)};
    let image=match strict{
        Ok(image)=>image,
        Err(e)=>{
            println!("Runtime image admission rejected: {e:?}; inspecting metadata only");
            pe::Image::inspect_large_host(data,dll).map_err(|e|format!("Hosted metadata admission rejected: {e:?}"))?
        }
    };
    println!("image bytes={} sections={} library={}",image.image_size(),image.sections().count(),image.is_library());
    for (index,name) in [(1,"imports"),(3,"exception/unwind"),(5,"relocations"),(9,"TLS"),(10,"load config"),(11,"bound imports"),(12,"IAT"),(13,"delay imports")]{
        if let Some(d)=image.directory(index).filter(|d|d.size!=0){println!("directory {name}: {} bytes",d.size);}
    }
    match pe_imports::delayed_modules(&image){
        Ok((names,n))=>{
            println!("Delay-load dependency names: {n}");
            for name in names.iter().flatten(){println!("  {}",String::from_utf8_lossy(name));}
        },
        Err(e)=>println!("Delay metadata inspection rejected: {e:?}"),
    }
    if image.image_size()>pe::MAX_IMAGE_SIZE{return Err("Runtime mapping remains capped at 64 MiB".into())}
    let plan=pe_imports::Plan::parse(&image).map_err(|e|format!("current PE import admission rejected: {e:?}"))?;
    println!("{} import modules; {} import symbols",plan.modules().count(),plan.imports().count());
    for m in plan.modules(){
        println!("module {}: {} symbols",String::from_utf8_lossy(m.name),m.count);
    }
    println!("Structural admission only. No binding, sandbox, execution or browser claim.");
    Ok(())
}
fn audit(path:&Path)->Result<(),String>{
    let meta=fs::symlink_metadata(path).map_err(|e|e.to_string())?;
    if !meta.is_file()||meta.len()>LIMIT{return Err("regular PE file up to 512 MiB required".into())}
    let extension=path.extension().and_then(|e|e.to_str()).unwrap_or("");
    let dll=extension.eq_ignore_ascii_case("dll");
    if !dll&&!extension.eq_ignore_ascii_case("exe"){return Err("select .exe or .dll".into())}
    let f=File::open(path).map_err(|e|e.to_string())?;
    if !f.metadata().map_err(|e|e.to_string())?.is_file(){return Err("not a regular file".into())}
    let mut data=Vec::new();
    f.take(LIMIT+1).read_to_end(&mut data).map_err(|e|e.to_string())?;
    if data.len() as u64>LIMIT{return Err("input exceeded limit".into())}
    println!("Auditing {}",path.display());
    inspect(&data,dll)
}
fn main(){
    let paths:Vec<_>=std::env::args_os().skip(1).collect();
    if paths.is_empty()||paths.len()>64{eprintln!("usage: audit-chromium <upstream .exe or .dll> ... (1–64 files)");std::process::exit(1)}
    let mut failed=false;
    for p in paths{if let Err(e)=audit(Path::new(&p)){eprintln!("{}: {e}",Path::new(&p).display());failed=true;}}
    if failed{std::process::exit(2)}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn invalid_binary(){assert!(inspect(b"not a PE",false).is_err());assert!(inspect(b"not a DLL",true).is_err());}
}
