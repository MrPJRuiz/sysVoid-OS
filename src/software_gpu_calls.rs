//! Private sysVoid rendering ABI. Never advertised as D3D12.
#[path="dxil_container.rs"]
mod shader_container;
use crate::{file_calls::UserMemory,software_gpu::{Device,State,Command,Handle,Vertex,Shader,PIXELS}};
fn state(n:u64)->Option<State>{match n{0=>Some(State::CopyDest),1=>Some(State::CopySource),2=>Some(State::RenderTarget),3=>Some(State::Present),4=>Some(State::ShaderRead),_=>None}}
fn command(bytes:&[u8])->Option<Command>{
    if bytes.len()!=48{return None;}
    let q=|i:usize|u64::from_le_bytes(bytes[8*i..8*i+8].try_into().unwrap());
    let target=Handle::from_raw(q(1));
    match q(0){
        0 if q(4)==0&&q(5)==0=>Some(Command::Barrier{resource:target,from:state(q(2))?,to:state(q(3))?}),
        1 if q(2)<=0xffffff&&q(3)==0&&q(4)==0&&q(5)==0=>Some(Command::Clear{target,color:q(2)as u32}),
        2 if q(3)==0&&q(4)==0&&q(5)==0=>Some(Command::Copy{source:Handle::from_raw(q(2)),target}),
        3 if q(2)>>48==0&&q(4)<=255&&q(5)==0=>{
            let v=q(2).to_le_bytes();let s=q(3).to_le_bytes();
            Some(Command::Triangle{target,vertices:core::array::from_fn(|i|Vertex{x:v[2*i],y:v[2*i+1]}),
                shader:Shader{base:[s[0],s[1],s[2]],x:[s[3],s[4],s[5]],y:[s[6],s[7],q(4)as u8]}})
        }
        4 if q(2)<=65535&&q(3)==0&&q(4)==0&&q(5)==0=>Some(Command::ClearDepth{target,value:q(2)as u16}),
        5 if bytes[44..48]==[0;4]=>{
            use crate::software_gpu::depth::{Vertex,Program};
            let vertices=core::array::from_fn(|i|{let b=16+4*i;Vertex{x:bytes[b],y:bytes[b+1],z:u16::from_le_bytes([bytes[b+2],bytes[b+3]])}});
            let words=core::array::from_fn(|i|u32::from_le_bytes(bytes[28+4*i..32+4*i].try_into().unwrap()));
            Some(Command::DepthTriangle{target,vertices,program:Program::new(words)?})
        }
        6=>{
            use crate::software_gpu::texture::Vertex;
            let vertices=core::array::from_fn(|i|{let at=24+8*i;let s=|n|i16::from_le_bytes([bytes[at+n],bytes[at+n+1]]);
                Vertex{x:s(0),y:s(2),z:s(4),u:bytes[at+6],v:bytes[at+7]}});
            Some(Command::TexturedTriangle{target,texture:Handle::from_raw(q(2)),vertices})
        }
        _=>None
    }
}
pub fn call(device:&mut Device,mem:&mut impl UserMemory,op:u64,args:[u64;5])->u64{
    let [a,b,c,_,_]=args;
    match op{
        96=>state(a).and_then(|s|device.allocate(s).ok()).map_or(0,Handle::raw),
        97=>{
            if !(1..=16).contains(&c){return 0;}
            let n=c as usize;let mut bytes=[0;48*16];
            if !mem.copy_in(b,&mut bytes[..48*n]){return 0;}
            let mut cmds=[Command::Clear{target:Handle::from_raw(0),color:0};16];
            for i in 0..n{
                let Some(cmd)=command(&bytes[48*i..48*i+48])else{return 0;};cmds[i]=cmd;
            }
            u64::from(device.submit(a,&cmds[..n]).is_ok())
        }
        98=>{
            if c!=4096{return 0;}
            let Ok(pixels)=device.present(Handle::from_raw(a))else{return 0;};
            let mut out=[0;PIXELS*4];
            for (i,&pixel) in pixels.iter().enumerate(){out[4*i..4*i+4].copy_from_slice(&pixel.to_le_bytes());}
            u64::from(mem.copy_out(b,&out))
        }
        99=>u64::from(device.release(Handle::from_raw(a)).is_ok()),
        100=>device.completed(),
        101=>{
            if c!=4096{return 0;}let mut bytes=[0;4096];
            if !mem.copy_in(b,&mut bytes){return 0;}
            let pixels=core::array::from_fn(|i|u32::from_le_bytes(bytes[4*i..4*i+4].try_into().unwrap()));
            u64::from(device.upload(Handle::from_raw(a),&pixels).is_ok())
        }
        102=>u64::from(device.create_chain().is_ok()),
        103=>device.back().map_or(0,Handle::raw),
        104=>u64::from(device.flip(a).is_ok()),
        105=>device.front().map_or(0,Handle::raw),
        106=>u64::from(device.destroy_chain().is_ok()),
        // Structural metadata only. No program is installed or executed.
        107=>{
            if !(32..=shader_container::MAX as u64).contains(&b)||c==0{return 0;}
            let mut bytes=[0;shader_container::MAX];let n=b as usize;
            if a.checked_add(b).is_none_or(|end|c<end&&a<c.saturating_add(24))
                ||!mem.copy_in(a,&mut bytes[..n]){return 0;}
            let Some(meta)=shader_container::inspect(&bytes[..n])else{return 0;};
            u64::from(mem.copy_out(c,&meta.encode()))
        }
        _=>0,
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn records_reject_reserved_fields_and_decode_shader(){
        let mut raw=[0;48];raw[..8].copy_from_slice(&3u64.to_le_bytes());
        raw[16..24].copy_from_slice(&0x180404180404u64.to_le_bytes());
        raw[24..32].copy_from_slice(&0x0400000004801020u64.to_le_bytes());
        let Command::Triangle{vertices,shader,..}=command(&raw).unwrap()else{panic!()};
        assert_eq!(vertices,[Vertex{x:4,y:4},Vertex{x:24,y:4},Vertex{x:4,y:24}]);
        assert_eq!(shader,Shader{base:[32,16,128],x:[4,0,0],y:[0,4,0]});
        raw[47]=1;assert!(command(&raw).is_none());
        raw[47]=0;raw[33]=1;assert!(command(&raw).is_none());
    }
}
