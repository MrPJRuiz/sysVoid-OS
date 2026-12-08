//! Hosted qualification of the exact native software DXIL device path.
#[path="../src/shader_container.rs"] mod shader_container;
#[path="../src/shader_signature.rs"] mod shader_signature;
#[path="../src/shader_bitstream.rs"] mod shader_bitstream;
#[path="../src/shader_types.rs"] mod shader_types;
#[path="../src/shader_metadata.rs"] mod shader_metadata;
#[path="../src/shader_module_values.rs"] mod shader_module_values;
#[path="../src/software_gpu.rs"] mod software_gpu;
#[path="../src/file_calls.rs"] mod file_calls;
#[path="../src/win32_d3d12_objects.rs"] mod win32_d3d12_objects;
use std::io::Read;

fn read(path:&std::ffi::OsStr)->Result<Vec<u8>,String>{
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    if !file.metadata().map_err(|e|e.to_string())?.is_file(){return Err("regular file required".into());}
    let mut bytes=Vec::new();
    file.take(shader_container::MAX_BYTES as u64+1).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>shader_container::MAX_BYTES{return Err("shader byte budget exceeded".into());}
    Ok(bytes)
}
fn run()->Result<(),String>{
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    let [vs,ps,overflow,root10,root11,cbv10,cbv11,cbv_pixel,srv_root,srv_pixel,point_root,linear_root,sampled_pixel,dynamic_root,wrap_root,mirror_root,border_root,mip_pixel]=args.as_slice()else{return Err("usage: check-dxil-draw VS PS OVERFLOW_PS ROOT10 ROOT11 CBV10 CBV11 CBV_PIXEL SRV_ROOT SRV_PIXEL POINT_ROOT LINEAR_ROOT SAMPLED_PIXEL DYNAMIC_ROOT WRAP_ROOT MIRROR_ROOT BORDER_ROOT MIP_PIXEL".into());};
    let vs=read(vs)?;let ps=read(ps)?;let overflow=read(overflow)?;
    software_gpu::dxil_draw::qualification(&vs,&ps,&overflow).map_err(|e|format!("DXIL draw: {e:?}"))?;
    let root10=read(root10)?;let root11=read(root11)?;
    if !win32_d3d12_objects::dxil_cbv_qualification(&read(cbv10)?,&read(cbv11)?){return Err("serialized root CBV qualification failed".into());}
    if !win32_d3d12_objects::dxil_cbv_draw_qualification(&vs,&read(cbv_pixel)?,&read(cbv10)?,&read(cbv11)?){return Err("DXIL CBV rendering qualification failed".into());}
    if !win32_d3d12_objects::dxil_srv_draw_qualification(&vs,&read(srv_pixel)?,&read(srv_root)?){return Err("DXIL SRV rendering qualification failed".into());}
    for root in [point_root,linear_root]{
        if !win32_d3d12_objects::dxil_srv_draw_qualification(&vs,&read(sampled_pixel)?,&read(root)?){return Err("DXIL sampled rendering qualification failed".into());}
    }
    if !win32_d3d12_objects::dxil_srv_draw_qualification(&vs,&read(sampled_pixel)?,&read(dynamic_root)?){return Err("DXIL dynamic sampler rendering qualification failed".into());}
    for root in [wrap_root,mirror_root,border_root]{if !win32_d3d12_objects::dxil_srv_draw_qualification(&vs,&read(sampled_pixel)?,&read(root)?){return Err("DXIL addressed static sampler draw failed".into());}}
    if !win32_d3d12_objects::dxil_mip_draw_qualification(&vs,&read(mip_pixel)?,&read(dynamic_root)?){return Err("DXIL native mip qualification failed".into());}
    println!("PASS: DXIL explicit LOD, subresource upload, MaxLOD and rollback");
    println!("PASS: DXIL static addressed draws and multi-format SRV readback");
    println!("PASS: DXIL dynamic sampler binding, point/linear rendering and rollback");
    println!("PASS: DXIL static point/linear sampler rendering, all pixels and rollback");
    println!("PASS: DXIL SRV upload, barriers, all pixels and rollback");
    println!("PASS: DXIL CBV rendering and transaction rollback");
    println!("PASS: genuine DXC root CBV 1.0 and 1.1 binding, alignment and generation validation");
    if !win32_d3d12_objects::dxil_guest_qualification(&vs,&ps,&overflow,&root10,&root11){return Err("standard DXIL recorded RGBA command qualification failed".into());}
    println!("PASS: experimental public device ABI, serialized DXC root signatures 1.0 and 1.1, public PSO creation and draw dispatch");
    println!("PASS: standard DXIL recorded RGBA command ownership and rollback");
    println!("PASS: standard DXIL RGB24 triangle all 1024 pixels, depth/viewport/scissor, culling, owned pipeline lifetime, late arithmetic rollback, fence and stage rejection");
    Ok(())
}
fn main(){if let Err(e)=run(){eprintln!("{e}");std::process::exit(1);}}
