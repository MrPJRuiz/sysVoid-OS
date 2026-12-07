#[path = "../../../src/load_layout.rs"]
mod load_layout;
#[cfg(test)]
#[path = "../../../src/pe_binding.rs"]
mod pe_binding;
#[cfg(test)]
#[path = "../../../src/pe_pair_process.rs"]
mod pe_pair_process;
#[path = "../../../src/pe.rs"]
mod pe;
#[path = "../../../src/pe_exports.rs"]
mod pe_exports;
#[path = "../../../src/pe_imports.rs"]
mod pe_imports;
#[path = "../../../src/pe_process.rs"]
mod pe_process;
#[path = "../../../src/pe_reloc.rs"]
mod pe_reloc;
fn main() {
    if let Err(error) = run() {
        eprintln!("PE inspection refused: {error}");
        std::process::exit(1);
    }
}
fn run() -> Result<(), String> {
    use std::io::Read;
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (planning, relocation, library, path) =
        match args.as_slice() {
            [path] => (false, None, false, path),
            [mode, path] if mode == "--dll" => (false, None, true, path),
            [mode, path] if mode == "--plan" => (true, None, false, path),
            [mode, base, path] if mode == "--relocate" => {
                let base = usize::from_str_radix(base.strip_prefix("0x").ok_or("hexadecimal base required")?,16).map_err(|e| e.to_string())?;
                (true, Some(base), false, path)
            },
            _ => return Err(
                "usage: sysvoid-pe-check [--dll | --plan | --relocate 0xBASE] FILE (inspection only; never executes a program)"
                    .into(),
            ),
        };
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("regular file required".into());
    }
    const LIMIT: u64 = 128 * 1024 * 1024;
    let mut data = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > LIMIT {
        return Err("inspector file limit exceeded".into());
    }
    let image = if library {
        pe::Image::inspect_dll(&data)
    } else {
        pe::Image::parse(&data)
    }
    .map_err(|e| format!("{e:?}"))?;
    let mut staged = vec![0xa5; image.image_size()];
    image
        .stage_into(&mut staged)
        .map_err(|e| format!("{e:?}"))?;
    println!(
        "PE32+ x64 {:?}: base={:#x} entry_rva={:#x} image_bytes={} sections={}",
        image.subsystem(),
        image.preferred_base(),
        image.entry_rva(),
        image.image_size(),
        image.sections().count()
    );
    for section in image.sections() {
        println!(
            "section={:?} rva={:#x} read={} write={} execute={}",
            core::str::from_utf8(&section.name).unwrap_or("<non-UTF8>"),
            section.rva,
            section.readable(),
            section.writable(),
            section.executable()
        );
    }
    let imports = pe_imports::Plan::parse(&image).map_err(|e| format!("imports: {e:?}"))?;
    for module in imports.modules() {
        println!(
            "DLL={:?} first={} imports={}",
            core::str::from_utf8(module.name).unwrap(),
            module.first,
            module.count
        );
    }
    for request in imports.imports() {
        match request.symbol {
            pe_imports::Symbol::Name { hint, name } => println!(
                "import module={} iat_rva={:#x} name={:?} hint={}",
                request.module,
                request.iat_rva,
                core::str::from_utf8(name).unwrap(),
                hint
            ),
            pe_imports::Symbol::Ordinal(ordinal) => println!(
                "import module={} iat_rva={:#x} symbol=Ordinal({})",
                request.module, request.iat_rva, ordinal
            ),
        }
    }
    println!("Import inspection only; DLL binding is unavailable.");
    if library {
        let exports = pe_exports::Plan::parse(&image).map_err(|e| format!("exports: {e:?}"))?;
        println!(
            "DLL export name={:?}",
            core::str::from_utf8(exports.dll_name()).unwrap()
        );
        for name in exports.names() {
            println!(
                "export name={:?} ordinal={}",
                core::str::from_utf8(name.name).unwrap(),
                exports
                    .by_name(name.name)
                    .ok_or("validated export name missing")?
                    .ordinal
            );
        }
        for export in exports.exports() {
            match export.target {
                pe_exports::Target::Forwarder(text) => println!(
                    "export ordinal={} target=Forwarder({:?})",
                    export.ordinal,
                    core::str::from_utf8(text).unwrap()
                ),
                target => println!("export ordinal={} target={:?}", export.ordinal, target),
            }
        }
        println!("DLL inspection only; no binding or initialization.");
    }
    if planning {
        let plan = match relocation {
            Some(base) => pe_process::Plan::relocated(&data, base, &mut staged),
            None => pe_process::Plan::parse(&data),
        }
        .map_err(|e| format!("process plan: {e:?}"))?;
        let layout = plan
            .layout()
            .map_err(|e| format!("process layout: {e:?}"))?;
        println!(
            "Prototype preferred_base={:#x} load_base={:#x} bridge_entry={:#x}",
            plan.image().preferred_base(),
            plan.load_base(),
            layout.entry()
        );
        for m in layout.segments() {
            println!(
                "mapping={:#x} pages={} writable={} executable={}",
                m.address,
                m.page_count(),
                m.writable(),
                m.executable()
            );
        }
    }
    println!("Image staged as data; Windows execution is unavailable.");
    Ok(())
}

#[cfg(test)]
#[path = "../../../src/win32_env.rs"]
mod win32_env;

#[cfg(test)]
#[path = "../../../src/pe_multi_process.rs"]
mod pe_multi_process;

#[cfg(test)]
#[path = "../../../src/file_calls.rs"]
mod file_calls;
#[cfg(test)]
#[path = "../../../src/win32_files.rs"]
mod win32_files;

#[cfg(test)]
#[path = "../../../src/frame_span.rs"]
mod frame_span;
