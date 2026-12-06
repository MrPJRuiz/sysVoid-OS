//! Restricted process path metadata and deterministic lexical resolution.
//! The fixture directory catalog is not a live filesystem.
use crate::file_calls::UserMemory;
use super::read_string;
const MAX:usize=260;
type Result<T>=core::result::Result<T,u32>;
#[derive(Clone,Copy)]
struct Path { units:[u16;MAX], len:usize }
impl Path {
    fn ascii(s:&[u8])->Self {
        let mut p=Self{units:[0;MAX],len:s.len()};
        for (i,&b) in s.iter().enumerate(){p.units[i]=u16::from(b);}
        p
    }
    fn slice(&self)->&[u16]{&self.units[..self.len]}
}
fn same(a:&[u16],b:&[u16])->bool{
    a.len()==b.len() && a.iter().zip(b).all(|(&x,&y)|{
        x==y || x<=127 && y<=127 && (x as u8).eq_ignore_ascii_case(&(y as u8))
    })
}
fn valid_component(s:&[u16])->bool{
    if s.is_empty() || s.len()>255 || matches!(s[0],32|46) || matches!(s.last(),Some(32|46)){return false;}
    if s.iter().any(|&u|u>127 || !((u as u8).is_ascii_alphanumeric()||b"_.- ".contains(&(u as u8)))){return false;}
    let stem=s.split(|&u|u==46).next().unwrap();
    if stem.last()==Some(&32){return false;}
    let mut ascii=[0u8;255];
    for (i,&u) in stem.iter().enumerate(){ascii[i]=(u as u8).to_ascii_lowercase();}
    let stem=&ascii[..stem.len()];
    !matches!(stem,b"con"|b"prn"|b"aux"|b"nul")
        && !(stem.len()==4 && matches!(&stem[..3],b"com"|b"lpt") && stem[3].is_ascii_digit())
}
fn resolve(cwd:&Path,input:&[u16])->Result<Path>{
    if input.is_empty() || input.len()>=MAX{return Err(123);}
    let (mut p,rest)=if input.len()>=3 && matches!(input[0],67|99) && input[1]==58 && input[2]==92 {
        (Path::ascii(br"C:\"),&input[3..])
    }else if input[0]==92 || input.contains(&58){
        return Err(123);
    }else{(*cwd,input)};
    if rest.is_empty(){return Ok(p);}
    for component in rest.split(|&u|u==92){
        // Do not allow traversal, dot aliases, device names or empty components.
        if !valid_component(component){return Err(123);}
        let sep=usize::from(p.len>3);
        let end=p.len.checked_add(sep+component.len()).filter(|&n|n<MAX).ok_or(206u32)?;
        if sep!=0{p.units[p.len]=92;p.len+=1;}
        p.units[p.len..end].copy_from_slice(component);
        p.len=end;
    }
    Ok(p)
}
fn encode(path:&[u16],memory:&mut impl UserMemory,out:u64)->Result<()>{
    let n=(path.len()+1)*2;
    if out==0 || !memory.validate(out,n,true){return Err(998);}
    let mut bytes=[0;MAX*2];
    for (i,&u) in path.iter().enumerate(){bytes[2*i..2*i+2].copy_from_slice(&u.to_le_bytes());}
    if !memory.copy_out(out,&bytes[..n]){return Err(998);}
    Ok(())
}
pub struct Paths { executable:Path, cwd:Path }
impl Paths{
    pub fn fixture()->Self{
        Self{executable:Path::ascii(br"C:\Program Files\sysVoid\env.exe"),cwd:Path::ascii(br"C:\Program Files\sysVoid")}
    }
    pub fn current(&self)->&[u16]{self.cwd.slice()}
    pub fn set_current(&mut self,input:&[u16])->Result<()>{
        let candidate=resolve(&self.cwd,input)?;
        // Only the explicitly configured virtual test directories exist here.
        for path in [br"C:\" as &[u8],br"C:\Windows",br"C:\Temp",br"C:\Program Files",br"C:\Program Files\sysVoid"]{
            let known=Path::ascii(path);
            if same(known.slice(),candidate.slice()){self.cwd=known;return Ok(());}
        }
        Err(3)
    }
    pub fn current_user(&self,memory:&mut impl UserMemory,capacity:u32,out:u64)->Result<u64>{
        if (capacity as usize)<=self.cwd.len{return Ok((self.cwd.len+1)as u64);}
        encode(self.cwd.slice(),memory,out)?;
        Ok(self.cwd.len as u64)
    }
    pub fn set_user(&mut self,memory:&impl UserMemory,ptr:u64)->Result<u64>{
        let mut input=[0;MAX];
        let n=read_string(memory,ptr,&mut input)?;
        self.set_current(&input[..n])?;
        Ok(1)
    }
    /// Module handle NULL denotes the executable; the only mapped DLL in this
    /// probe is the trusted original Kernel32 at its explicitly selected base.
    pub fn module_user(&self,memory:&mut impl UserMemory,module:u64,out:u64,capacity:u32)->Result<(u64,bool)>{
        let dll=Path::ascii(br"C:\Windows\System32\Kernel32.dll");
        let path=match module{
            0|0x7f8000010000=>&self.executable,
            0x7f8000020000=>&dll,
            _=>return Err(6),
        };
        if capacity==0{return Err(122);}
        let n=path.len.min(capacity as usize-1);
        encode(&path.slice()[..n],memory,out)?;
        if n<path.len{Ok((u64::from(capacity),true))}else{Ok((n as u64,false))}
    }
    /// GetFullPathNameW: lexical only, no existence or executable search.
    /// The optional file-part output is a checked pointer into the output string.
    pub fn full_user(&self,memory:&mut impl UserMemory,input:u64,capacity:u32,out:u64,part:u64)->Result<u64>{
        let mut raw=[0;MAX];
        let n=read_string(memory,input,&mut raw)?;
        let path=resolve(&self.cwd,&raw[..n])?;
        if (capacity as usize)<=path.len{return Ok((path.len+1)as u64);}
        let bytes=(path.len+1)*2;
        if out==0 || !memory.validate(out,bytes,true){return Err(998);}
        let end=out.checked_add(bytes as u64).ok_or(998u32)?;
        let mut file_part=0;
        if part!=0{
            if !memory.validate(part,8,true) || (out<part.checked_add(8).ok_or(998u32)? && part<end){return Err(998);}
            if path.len>3{
                let i=path.slice().iter().rposition(|&u|u==92).unwrap()+1;
                file_part=out.checked_add((2*i)as u64).ok_or(998u32)?;
            }
        }
        encode(path.slice(),memory,out)?;
        if part!=0 && !memory.copy_out(part,&file_part.to_le_bytes()){return Err(998);}
        Ok(path.len as u64)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn w(s:&str)->Vec<u16>{s.encode_utf16().collect()}
    #[test]
    fn private_working_directories_and_restricted_relative_resolution(){
        let mut a=Paths::fixture();let b=Paths::fixture();
        a.set_current(&w(r"c:\TEMP")).unwrap();
        assert_eq!(a.current(),w(r"C:\Temp"));
        assert_eq!(b.current(),w(r"C:\Program Files\sysVoid"));
        assert_eq!(resolve(&a.cwd,&w(r"app.exe")).unwrap().slice(),w(r"C:\Temp\app.exe"));
        for s in [r"..\x",r"C:foo",r"\\server\share",r"C:\NUL.txt",r"C:\Temp\.",r"C:\Temp\\file",r"C:\Temp\foo.",r"C:\Temp\x:stream",r"\root"]{
            assert_eq!(resolve(&a.cwd,&w(s)).err(),Some(123),"{s}");
        }
        assert_eq!(a.set_current(&w(r"C:\Missing")),Err(3));
        assert_eq!(a.current(),w(r"C:\Temp"));
        a.set_current(&w(r"C:\")).unwrap();
        a.set_current(&w("Windows")).unwrap();
        assert_eq!(a.current(),w(r"C:\Windows"));
    }
}
