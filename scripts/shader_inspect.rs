//! Read-only shader inspection; never executes or claims validation.
#[path="../src/shader_container.rs"]
mod shader_container;
#[path="../src/shader_signature.rs"]
mod shader_signature;
#[path="../src/shader_metadata.rs"]
mod shader_metadata;
#[path="../src/shader_module_values.rs"]
mod shader_module_values;
#[path="../src/shader_bitstream.rs"]
mod shader_bitstream;
#[path="../src/shader_ir.rs"]
mod shader_ir;
#[path="../src/shader_types.rs"]
mod shader_types;
#[path="../src/shader_arithmetic.rs"]
mod shader_arithmetic;
#[path="../src/shader_stage.rs"]
mod shader_stage;
use std::io::Read;
fn main(){
    if let Err(e)=run(){eprintln!("Shader inspection refused: {e}");std::process::exit(1);}
}
fn run()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);
    let first=args.next().ok_or("usage: shader-inspect [--bitcode | --signatures | --link-signatures | --srv-root-table | --dxil-metadata | --dxil-entry | --dxil-cbuffer | --dxil-texture | --dxil-binding | --dxil-io | --dxil-eval-io | --dxil-eval-cbv | --dxil-eval-texture | --records | --eval-integer | --eval-f32 | --stage-vertex | --stage-pixel] FILE [arguments]")?;
    if first=="--srv-dynamic-sampler"{
        let path=args.next().ok_or("missing root signature")?;
        if args.next().is_some(){return Err("usage: shader-inspect --srv-dynamic-sampler FILE".into());}
        let bytes=read_shader_file(path)?;
        let version=shader_container::srv_dynamic_sampler_tables(&bytes).ok_or("restricted dynamic sampler: unsupported layout")?;
        println!("srv_dynamic_sampler_tables=true version={version}");
        return Ok(());
    }
    if first=="--srv-addressed-sampler"{
        let path=args.next().ok_or("missing root signature")?;
        if args.next().is_some(){return Err("usage: shader-inspect --srv-addressed-sampler FILE".into());}
        let bytes=read_shader_file(path)?;
        let (table,sampler)=shader_container::single_srv_addressed_sampler(&bytes).ok_or("restricted addressed sampler: unsupported layout")?;
        println!("srv_addressed_sampler=true version={} filter={:?} address={:?} border={}",table.version,sampler.filter,sampler.address,sampler.border);
        return Ok(());
    }
    if first=="--srv-static-sampler"{
        let path=args.next().ok_or("missing root signature")?;
        if args.next().is_some(){return Err("usage: shader-inspect --srv-static-sampler FILE".into());}
        let bytes=read_shader_file(path)?;
        let (table,filter)=shader_container::single_srv_static_sampler(&bytes).ok_or("restricted static sampler: unsupported layout")?;
        println!("single_srv_static_sampler=true version={} filter={:?}",table.version,filter);
        println!("Static layout only; sampled shader execution is not enabled.");
        return Ok(());
    }
    if first=="--srv-root-table"{
        let path=args.next().ok_or("missing root signature")?;
        if args.next().is_some(){return Err("usage: shader-inspect --srv-root-table FILE".into());}
        let bytes=read_shader_file(path)?;
        let table=shader_container::single_srv_root_table(&bytes).ok_or("restricted SRV root table: unsupported layout")?;
        println!("single_srv_root_table=true version={} pixel_only={}",table.version,table.pixel_only);
        println!("Root layout only; descriptor heap binding and texture rendering remain unsupported.");
        return Ok(());
    }
    if first=="--link-signatures"{
        let vertex=args.next().ok_or("missing vertex container")?;
        let pixel=args.next().ok_or("missing pixel container")?;
        if args.next().is_some(){return Err("usage: shader-inspect --link-signatures VERTEX PIXEL".into());}
        let vb=read_shader_file(vertex)?;
        let pb=read_shader_file(pixel)?;
        let vc=shader_container::Container::parse(&vb).map_err(|e|format!("vertex container: {e:?}"))?;
        let pc=shader_container::Container::parse(&pb).map_err(|e|format!("pixel container: {e:?}"))?;
        let vs=shader_signature::StageSignatures::inspect(&vc).map_err(|e|format!("vertex signature: {e:?}"))?;
        let ps=shader_signature::StageSignatures::inspect(&pc).map_err(|e|format!("pixel signature: {e:?}"))?;
        shader_signature::StageSignatures::link_simple(&vs,&ps).map_err(|e|format!("restricted signature linkage: {e:?}"))?;
        println!("simple_float4_link=true");
        println!("Signature linkage only; DXIL metadata, authentication and execution remain unverified.");
        return Ok(());
    }
    let signatures=first=="--signatures";
    let metadata=first=="--dxil-metadata";
    let entry=first=="--dxil-entry";
    let cbuffer=first=="--dxil-cbuffer";
    let texture=first=="--dxil-texture";
    let binding=first=="--dxil-binding";
    let io=first=="--dxil-io";
    let tgsi=first=="--dxil-tgsi";
    let eval_cbv=first=="--dxil-eval-cbv";
    let mip_mode=if first=="--dxil-eval-mip-point"{Some(shader_module_values::TextureFilter::Point)}else if first=="--dxil-eval-mip-linear"{Some(shader_module_values::TextureFilter::Linear)}else{None};
    let sampled=if first=="--dxil-eval-point"{Some(shader_module_values::TextureFilter::Point)}else if first=="--dxil-eval-linear"{Some(shader_module_values::TextureFilter::Linear)}else{None};
    let eval_texture=first=="--dxil-eval-texture"||sampled.is_some()||mip_mode.is_some();
    let eval_io=first=="--dxil-eval-io"||eval_cbv||eval_texture;
    let raw=first=="--bitcode";
    let records=first=="--records";
    let float=first=="--eval-f32";
    let stage=if first=="--stage-vertex"{Some(shader_stage::Stage::Vertex)}else if first=="--stage-pixel"{Some(shader_stage::Stage::Pixel)}else{None};
    let evaluate=first=="--eval-integer"||float||stage.is_some();
    let path=if raw||evaluate||records||signatures||metadata||entry||cbuffer||texture||binding||io||eval_io||tgsi{args.next().ok_or("missing bitcode file")?}else{first};
    let mut raw_inputs=Vec::new();
    if evaluate||eval_io{for arg in args.by_ref(){if raw_inputs.len()==16*shader_arithmetic::MAX_LANES{return Err("too many arguments".into());}raw_inputs.push(arg);}}
    if args.next().is_some(){return Err("usage: shader-inspect [--bitcode | --signatures | --link-signatures | --srv-root-table | --dxil-metadata | --dxil-entry | --dxil-cbuffer | --dxil-texture | --dxil-binding | --dxil-io | --dxil-eval-io | --dxil-eval-cbv | --dxil-eval-texture | --records | --eval-integer | --eval-f32 | --stage-vertex | --stage-pixel] FILE [arguments]".into());}
    let bytes=read_shader_file(path)?;
    if let Some(stage)=stage{
        let p=shader_stage::StageProgram::compile(&bytes,stage).map_err(|e|format!("stage compile: {e:?}"))?;
        if raw_inputs.len()!=p.inputs()*4{return Err("incorrect stage input count".into());}
        let mut registers=[[0.0f32;4];2];
        for (i,v) in raw_inputs.iter().enumerate(){registers[i/4][i%4]=v.to_str().ok_or("non-UTF8 input")?.parse().map_err(|_|"invalid f32")?;}
        let registers=&registers[..p.inputs()];
        match stage{
            shader_stage::Stage::Vertex=>{let [a,b,c,d]=p.vertex_position(registers).map_err(|e|format!("stage execution: {e:?}"))?;println!("position={a},{b},{c},{d}");},
            shader_stage::Stage::Pixel=>{let [a,b,c,d]=p.pixel_rgba8(registers).map_err(|e|format!("stage execution: {e:?}"))?;println!("rgba8={a},{b},{c},{d}");}
        }
        return Ok(());
    }
    if evaluate{
        let p=shader_arithmetic::compile(&bytes).map_err(|e|format!("restricted arithmetic: {e:?}"))?;
        if p.is_float()!=float{return Err("arithmetic mode does not match function type".into());}
        let mut inputs=Vec::new();let mut offset=0;
        for i in 0..p.arguments(){
            let shape=p.argument_shape(i).ok_or("missing argument shape")?;
            for _ in 0..shape.lanes{
                let v=raw_inputs.get(offset).ok_or("missing argument")?.to_str().ok_or("non-UTF8 input")?;
                inputs.push(if shape.float{u64::from(v.parse::<f32>().map_err(|_|"invalid f32")?.to_bits())}else{v.parse::<u64>().map_err(|_|"invalid unsigned integer")?});
                offset+=1;
            }
        }
        if offset!=raw_inputs.len(){return Err("unexpected arguments".into());}
        if p.lanes()>1{
            let result=p.run_vector(&inputs).map_err(|e|format!("vector arguments: {e:?}"))?;
            println!("width={} lanes={} arguments={} instructions={}",p.width(),p.lanes(),p.arguments(),p.instructions());
            print!("result=");
            for (i,&value) in result[..p.lanes()].iter().enumerate(){
                if i!=0{print!(",");}
                if float{print!("{}",f32::from_bits(value as u32));}else{print!("{value}");}
            }
            println!();return Ok(());
        }
        let result=p.run(&inputs).map_err(|e|format!("arithmetic arguments: {e:?}"))?;
        println!("width={} arguments={} constants={} instructions={}",p.width(),p.arguments(),p.constants(),p.instructions());
        if float{println!("result={}",f32::from_bits(result as u32));}else{println!("result={result}");}return Ok(());
    }
    if records{
        shader_bitstream::inspect_events(&bytes,|e|match e{
            shader_bitstream::Event::Enter{block,parent}=>println!("enter {block} parent={parent:?}"),
            shader_bitstream::Event::Exit{block}=>println!("exit {block}"),
            shader_bitstream::Event::Record(r)=>println!("block={} code={} operands={:?} blob_bytes={}",r.block,r.code,r.operands,r.blob.map_or(0,|b|b.len()))
        }).map_err(|e|format!("LLVM bitstream: {e:?}"))?;return Ok(());
    }
    if raw{return inspect_bitcode(&bytes);}
    let container=shader_container::Container::parse(&bytes).map_err(|e|format!("{e:?}"))?;
    let program=container.program().map_err(|e|format!("{e:?}"))?;
    if texture{
        if program.encoding!=shader_container::Encoding::Dxil{return Err("DXIL container required for resource metadata".into());}
        let m=shader_metadata::inspect(program.payload,program.stage).map_err(|e|format!("DXIL texture metadata: {e:?}"))?;
        let row=shader_metadata::inspect_texture(program.payload,program.stage).map_err(|e|format!("DXIL texture metadata: {e:?}"))?;
        shader_module_values::inspect_texture_binding(program.payload,&m,program.major,program.minor).map_err(|e|format!("DXIL texture binding: {e:?}"))?;
        println!("single_texture2d_f32_binding=true");
        println!("name={:?} symbol_type={} symbol_value={}",core::str::from_utf8(&row.name[..row.len]).unwrap_or(""),row.symbol.ty,row.symbol.value);
        println!("resource_id=0 space=0 register=0 range=1 shape=2 samples=0 component=9");
        println!("Typed resource declaration only; texture instructions and rendering remain unsupported.");
        return Ok(());
    }
    if cbuffer{
        if program.encoding!=shader_container::Encoding::Dxil{return Err("DXIL container required for resource metadata".into());}
        let row=shader_metadata::inspect_cbuffer(program.payload,program.stage).map_err(|e|format!("DXIL constant-buffer metadata: {e:?}"))?;
        shader_module_values::inspect_cbuffer_types(program.payload,&row).map_err(|e|format!("DXIL constant-buffer metadata: {e:?}"))?;
        println!("single_cbuffer_metadata=true");
        println!("name={:?} symbol_type={} symbol_value={}",core::str::from_utf8(&row.name[..row.len]).unwrap_or(""),row.symbol.ty,row.symbol.value);
        for (name,value) in ["resource_id","space","register","range","byte_size"].into_iter().zip(row.fields){
            println!("{name}_type={} {name}_value_id={}",value.ty,value.value);
        }
        println!("Unresolved metadata references only; no shader resource execution.");
        return Ok(());
    }
    if entry||binding||io||eval_io||tgsi{
        if program.encoding!=shader_container::Encoding::Dxil{return Err("DXIL container required for entry metadata".into());}
        let m=shader_metadata::inspect(program.payload,program.stage).map_err(|e|format!("DXIL entry metadata: {e:?}"))?;
        if tgsi{
            let sig=shader_signature::StageSignatures::inspect(&container).map_err(|e|format!("signature: {e:?}"))?;
            sig.simple_float4().map_err(|e|format!("restricted signature: {e:?}"))?;
            if sig.input.elements().len()!=1||sig.input.elements()[0].register!=0||program.stage==0&&sig.input.elements()[0].system!=1{return Err("restricted TGSI input signature".into());}
            let p=shader_module_values::compile_stage_io(program.payload,&m,program.major,program.minor,&sig).map_err(|e|format!("TGSI lowering body: {e:?}"))?;
            let mut text=[0u8;4096];let n=p.emit_tgsi(program.stage,&mut text).map_err(|e|format!("TGSI lowering: {e:?}"))?;
            print!("{}",core::str::from_utf8(&text[..n-1]).map_err(|_|"invalid TGSI text")?);return Ok(());
        }
        if eval_io{
            let sig=shader_signature::StageSignatures::inspect(&container).map_err(|e|format!("signature: {e:?}"))?;
            sig.simple_float4().map_err(|e|format!("restricted signature: {e:?}"))?;
            if sig.input.elements().len()!=1||sig.input.elements()[0].register!=0{return Err("one register-zero float4 input required".into());}
            if let Some(filter)=mip_mode{
                // Fixed two-level 2x3 / 1x1 RGBA8 chain, explicit bytes.
                if raw_inputs.len()!=32{return Err("four float32 inputs and 28 mip texture bytes required".into());}
                let mut input=[0.0f32;4];let mut texels=[0u8;28];
                for (out,arg) in input.iter_mut().zip(&raw_inputs[..4]){*out=arg.to_str().ok_or("non-UTF8 mip input")?.parse().map_err(|_|"invalid mip f32")?;}
                for (out,arg) in texels.iter_mut().zip(&raw_inputs[4..]){*out=arg.to_str().ok_or("non-UTF8 mip byte")?.parse().map_err(|_|"invalid mip byte")?;}
                let p=shader_module_values::compile_stage_mipped(program.payload,&m,program.major,program.minor,&sig).map_err(|e|format!("DXIL mip body: {e:?}"))?;
                let chain=shader_module_values::TextureMipChain::new(2,3,2,shader_module_values::TextureFormat::Rgba8,&texels).map_err(|e|format!("DXIL mip chain: {e:?}"))?;
                let [a,b,c,d]=p.run_with_mip_sampler(input,chain,shader_module_values::TextureSampler::clamp(filter)).map_err(|e|format!("DXIL mip evaluation: {e:?}"))?;
                println!("result={a},{b},{c},{d}");
                return Ok(());
            }
            if eval_texture{
                // Fixed 2x3 explicit test image, no implicit file or resource access.
                if raw_inputs.len()!=28{return Err("28 float32 input and texture components required".into());}
                let mut input=[0.0f32;4];let mut texels=[[0.0f32;4];6];
                for (out,arg) in input.iter_mut().chain(texels.iter_mut().flatten()).zip(&raw_inputs){
                    *out=arg.to_str().ok_or("non-UTF8 texture input")?.parse().map_err(|_|"invalid texture f32")?;
                }
                let p=if sampled.is_some(){shader_module_values::compile_stage_sampled(program.payload,&m,program.major,program.minor,&sig)}else{shader_module_values::compile_stage_texture(program.payload,&m,program.major,program.minor,&sig)}.map_err(|e|format!("DXIL texture body: {e:?}"))?;
                let image=shader_module_values::TextureView::new(2,3,&texels).map_err(|e|format!("DXIL texture view: {e:?}"))?;
                let [a,b,c,d]=if let Some(filter)=sampled{p.run_with_sampler(input,image,filter)}else{p.run_with_texture(input,image)}.map_err(|e|format!("DXIL texture evaluation: {e:?}"))?;
                println!("result={a},{b},{c},{d}");
                println!("Restricted offline texture load only; GPU execution remains unverified.");
                return Ok(());
            }
            if raw_inputs.len()!=if eval_cbv{8}else{4}{return Err(if eval_cbv{"eight float32 input and CBV components required"}else{"four float32 input components required"}.into());}
            let mut input=[0.0f32;4];
            for (out,arg) in input.iter_mut().zip(&raw_inputs){*out=arg.to_str().ok_or("non-UTF8 input")?.parse().map_err(|_|"invalid f32")?;}
            let p=if eval_cbv{shader_module_values::compile_stage_cbv(program.payload,&m,program.major,program.minor,&sig)}else{shader_module_values::compile_stage_io(program.payload,&m,program.major,program.minor,&sig)}.map_err(|e|format!("DXIL stage I/O body: {e:?}"))?;
            let cbv=if eval_cbv{
                let mut cbv=[0.0f32;4];
                for (out,arg) in cbv.iter_mut().zip(&raw_inputs[4..]){*out=arg.to_str().ok_or("non-UTF8 CBV")?.parse().map_err(|_|"invalid CBV f32")?;}
                Some(cbv)
            }else{None};
            let [a,b,c,d]=p.run_with_cbv(input,cbv).map_err(|e|format!("DXIL stage I/O evaluation: {e:?}"))?;
            if let Some([i,j,k,l])=p.lanes(){println!("lanes={i},{j},{k},{l}");}else{println!("lanes=arithmetic");}
            println!("result={a},{b},{c},{d}");
            println!("Restricted offline float4 evaluation only; GPU execution remains unverified.");
            return Ok(());
        }
        if io{
            let i=shader_module_values::inspect_stage_io(program.payload,&m,program.major,program.minor).map_err(|e|format!("DXIL stage I/O declarations: {e:?}"))?;
            println!("stage_io_load={} stage_io_store={}",i.load,i.store);
            println!("Intrinsic declarations only; calls and execution remain unverified.");
            return Ok(());
        }
        if binding{
            let b=shader_module_values::inspect(program.payload,&m,program.major,program.minor).map_err(|e|format!("DXIL module binding: {e:?}"))?;
            println!("bound_entry={} shader_model={}.{} stage={}",m.entry_name(),b.major,b.minor,m.stage);
            println!("module_values={} function_id={}",b.values,b.function_id);
            println!("Entry function and shader-model binding only; instructions and execution remain unverified.");
            return Ok(());
        }
        println!("entry_stage={} entry_name={}",m.stage,m.entry_name());
        println!("metadata_nodes={} named_nodes={} function_type_id={} function_value_id={} model_major_value_id={} model_minor_value_id={}",m.nodes,m.named_nodes,m.function_type_id,m.function_value_id,m.model_major_value_id,m.model_minor_value_id);
        println!("Metadata graph shape only; LLVM value references and execution remain unverified.");
        return Ok(());
    }
    if metadata{
        if program.encoding!=shader_container::Encoding::Dxil{return Err("DXIL container required for metadata inventory".into());}
        inspect_dxil_metadata(program.payload)?;
        inspect_dxil_module_values(program.payload)?;
        return inspect_dxil_body(program.payload);
    }
    if signatures{
        let sig=shader_signature::StageSignatures::inspect(&container).map_err(|e|format!("signature: {e:?}"))?;
        println!("signature stage={}",sig.stage);
        for (direction,rows) in [("input",sig.input.elements()),("output",sig.output.elements())]{
            for e in rows{println!("{direction} name={} index={} system={} component={} register={} mask={} usage={} stream={} precision={}",e.name,e.index,e.system,e.component,e.register,e.mask,e.usage,e.stream,e.precision);}
        }
        println!("simple_float4={}",sig.simple_float4().is_ok());
        println!("Signature structure only; DXIL metadata and execution remain unverified.");
        return Ok(());
    }
    for part in container.parts(){println!("part={} bytes={}",String::from_utf8_lossy(&part.kind),part.data.len());}
    println!("encoding={:?} stage={} shader_model={}.{} payload_bytes={}",program.encoding,program.stage,program.major,program.minor,program.payload.len());
    if program.encoding==shader_container::Encoding::Dxil{inspect_bitcode(program.payload)?;}
    println!("Structural inspection only; authenticity, instructions and executable semantics are unverified.");
    Ok(())
}

fn inspect_bitcode(bytes:&[u8])->Result<(),String>{
    let stats=shader_bitstream::inspect(bytes,|_|{}).map_err(|e|format!("LLVM bitstream: {e:?}"))?;
    println!("bitstream blocks={} records={} operands={} abbreviations={} modules={}",stats.blocks,stats.records,stats.operands,stats.abbreviations,stats.modules);
    let ir=shader_ir::inspect(bytes).map_err(|e|format!("LLVM module inventory: {e:?}"))?;
    println!("module version={:?} types={} integers={} floats={} pointers={} vectors={} function_types={}",ir.version,ir.types,ir.integers,ir.floats,ir.pointers,ir.vectors,ir.function_types);
    println!("functions={} bodies={} basic_blocks={} binary_ops={} returns={} calls={} other_body_records={}",ir.function_records,ir.function_bodies,ir.basic_blocks,ir.binary_ops,ir.returns,ir.calls,ir.other_body_records);
    println!("constant_records={} metadata_records={} dx_entry_points={} dx_shader_model={} dx_resources={}",ir.constant_records,ir.metadata_records,ir.dx_entry_points,ir.dx_shader_model,ir.dx_resources);
    let table=shader_types::inspect(bytes).map_err(|e|format!("LLVM type references: {e:?}"))?;
    println!("resolved_types={} resolved_function_signatures={}",table.types().len(),table.functions().len());
    for f in table.functions(){
        let signature=table.signature(*f).ok_or("function signature unresolved")?;
        println!("function type={} declaration={} calling_convention={} signature={:?} type_ids={:?}",f.type_id,f.declaration,f.calling_convention,signature.kind,signature.references());
    }
    Ok(())
}

fn read_shader_file(path:std::ffi::OsString)->Result<Vec<u8>,String>{
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    if !file.metadata().map_err(|e|e.to_string())?.is_file(){return Err("regular file required".into());}
    let mut bytes=Vec::new();
    file.take(shader_container::MAX_BYTES as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>shader_container::MAX_BYTES{return Err("shader file exceeds byte budget".into());}
    Ok(bytes)
}

// Offline diagnostic only: bounded module-level metadata record inventory.
// Does not resolve metadata IDs or establish entry point validity.
fn inspect_dxil_metadata(bytes:&[u8])->Result<(),String>{
    use shader_bitstream::Event;
    const MAX_METADATA_RECORDS:usize=512;
    const MAX_METADATA_OPERANDS:usize=256;
    let mut active=false;
    let mut records=Vec::new();
    let mut over_budget=false;
    shader_bitstream::inspect_events(bytes,|event|match event{
        Event::Enter{block:15,parent:Some(8)}=>active=true,
        Event::Exit{block:15}=>active=false,
        Event::Record(r) if active&&r.block==15=>{
            if records.len()>=MAX_METADATA_RECORDS||r.operands.len()>MAX_METADATA_OPERANDS{
                over_budget=true;
            }else if !over_budget{
                records.push(format!("metadata code={} operands={:?} blob_bytes={}",r.code,r.operands,r.blob.map_or(0,|b|b.len())));
            }
        }
        _=>{}
    }).map_err(|e|format!("DXIL metadata bitstream: {e:?}"))?;
    if over_budget{return Err("DXIL metadata inventory exceeds diagnostic budget".into());}
    if records.is_empty(){return Err("no module-level DXIL metadata records".into());}
    println!("module_metadata_records={}",records.len());
    for record in records{println!("{record}");}
    println!("Metadata record inventory only; references and semantics remain unverified.");
    Ok(())
}

// Diagnostic inventory for value-ID binding. Record module-level constants
// and symbols separately from function-local ones, without assigning IDs.
fn inspect_dxil_module_values(bytes:&[u8])->Result<(),String>{
    use shader_bitstream::Event;
    let mut active=None;
    let mut records=Vec::new();
    let mut over_budget=false;
    shader_bitstream::inspect_events(bytes,|e|match e{
        Event::Enter{block,parent:Some(8)} if matches!(block,11|14|17)=>active=Some(block),
        Event::Exit{block} if active==Some(block)=>active=None,
        Event::Record(r) if r.block==8||active==Some(r.block)=>{
            if records.len()>=512||r.operands.len()>256{over_budget=true;}
            else if !over_budget{records.push(format!("module block={} code={} operands={:?} blob_bytes={}",r.block,r.code,r.operands,r.blob.map_or(0,|b|b.len())));}
        }
        _=>{}
    }).map_err(|e|format!("DXIL module value bitstream: {e:?}"))?;
    if over_budget{return Err("DXIL module value inventory exceeds diagnostic budget".into());}
    println!("module_value_records={}",records.len());
    for record in records{println!("{record}");}
    Ok(())
}

// Capture bounded function-body records, including local constant records.
fn inspect_dxil_body(bytes:&[u8])->Result<(),String>{
    use shader_bitstream::Event;
    let mut body=false;
    let mut local=false;
    let mut records=Vec::new();
    let mut over_budget=false;
    shader_bitstream::inspect_events(bytes,|e|match e{
        Event::Enter{block:12,parent:Some(8)}=>body=true,
        Event::Exit{block:12}=>body=false,
        Event::Enter{block:11,parent:Some(12)} if body=>local=true,
        Event::Exit{block:11} if local=>local=false,
        Event::Record(r) if body&&(r.block==12||local&&r.block==11)=>{
            if records.len()>=512||r.operands.len()>256{over_budget=true;}
            else if !over_budget{records.push(format!("body block={} code={} operands={:?} blob_bytes={}",r.block,r.code,r.operands,r.blob.map_or(0,|b|b.len())));}
        }
        _=>{}
    }).map_err(|e|format!("DXIL body bitstream: {e:?}"))?;
    if over_budget||records.is_empty(){return Err("DXIL body inventory absent or exceeds budget".into());}
    println!("body_records={}",records.len());
    for record in records{println!("{record}");}
    Ok(())
}
