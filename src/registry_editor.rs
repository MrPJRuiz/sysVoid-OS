//! Registry Editor controller, independent of framebuffer and input drivers.
//! All operations use the same authenticated Hive methods as Advapi32.
//! A caller supplies a trusted principal and must close the editor on logout.
use super::{Hive,Principal,Error,HKCU,QUERY,SET,CREATE,ENUM};
type Result<T> = core::result::Result<T,Error>;
const RIGHTS:u32=QUERY|SET|CREATE|ENUM;
const LIMIT:usize=96;
pub struct Editor {
    principal:Principal,
    key:u64,
    path:[u16;LIMIT],
    len:usize,
}
impl Editor {
    pub fn new(hive:&mut Hive,principal:Principal)->Result<Self> {
        let (key,_)=hive.open(principal,HKCU,&[],RIGHTS,false)?;
        Ok(Self{principal,key,path:[0;LIMIT],len:0})
    }
    pub fn path(&self)->&[u16] {&self.path[..self.len]}
    pub fn child<'a>(&self,hive:&'a Hive,index:usize)->Result<&'a [u8]> {
        hive.enum_key(self.principal,self.key,index)
    }
    pub fn value<'a>(&self,hive:&'a Hive,index:usize)->Result<(&'a [u8],u32,&'a [u8])> {
        hive.enum_value(self.principal,self.key,index)
    }
    /// Navigate by the exact displayed child name, never a stale row index.
    pub fn enter(&mut self,hive:&mut Hive,name:&[u16])->Result<()> {
        if name.is_empty() || name.contains(&92) {return Err(Error::Invalid);}
        let mut path=self.path;
        let mut n=self.len;
        if n!=0 {
            if n==LIMIT {return Err(Error::Limit);}
            path[n]=92;n+=1;
        }
        let end=n.checked_add(name.len()).filter(|&n|n<=LIMIT).ok_or(Error::Limit)?;
        path[n..end].copy_from_slice(name);
        let (next,_)=hive.open(self.principal,self.key,name,RIGHTS,false)?;
        if let Err(e)=hive.close(self.principal,self.key) {
            let _=hive.close(self.principal,next);
            return Err(e);
        }
        self.key=next;
        self.path=path;
        self.len=end;
        Ok(())
    }
    pub fn up(&mut self,hive:&mut Hive)->Result<()> {
        if self.len==0 {return Ok(());}
        let end=self.path().iter().rposition(|&c|c==92).unwrap_or(0);
        let (next,_)=hive.open(self.principal,HKCU,&self.path[..end],RIGHTS,false)?;
        if let Err(e)=hive.close(self.principal,self.key) {
            let _=hive.close(self.principal,next);
            return Err(e);
        }
        self.key=next;
        self.path[end..].fill(0);
        self.len=end;
        Ok(())
    }
    pub fn create_child(&self,hive:&mut Hive,name:&[u16])->Result<bool> {
        if name.is_empty() || name.contains(&92) {return Err(Error::Invalid);}
        let (key,created)=hive.open(self.principal,self.key,name,RIGHTS,true)?;
        hive.close(self.principal,key)?;
        Ok(created)
    }
    pub fn set_value(&self,hive:&mut Hive,name:&[u16],kind:u32,data:&[u8])->Result<()> {
        hive.set(self.principal,self.key,name,kind,data)
    }
    /// The front end must present a confirmation before invoking either delete.
    pub fn delete_child(&self,hive:&mut Hive,name:&[u16])->Result<()> {
        if name.is_empty() || name.contains(&92) {return Err(Error::Invalid);}
        hive.delete_key(self.principal,self.key,name)
    }
    pub fn delete_value(&self,hive:&mut Hive,name:&[u16])->Result<()> {
        hive.delete_value(self.principal,self.key,name)
    }
    pub fn close(self,hive:&mut Hive)->Result<()> {
        hive.close(self.principal,self.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{REG_DWORD,REG_BINARY};
    fn w(s:&str)->Vec<u16>{s.encode_utf16().collect()}
    #[test]
    fn editor_navigates_and_edits_real_hive_without_leaking_handles() {
        let p=Principal{uid:1000,task:80};
        let mut hive=Hive::new(p.uid).unwrap();
        let mut other=Hive::new(1001).unwrap();
        assert!(matches!(Editor::new(&mut other,p),Err(Error::Denied)));
        let mut editor=Editor::new(&mut hive,p).unwrap();
        assert_eq!(editor.child(&hive,0),Ok(&b"software"[..]));
        editor.enter(&mut hive,&w("software")).unwrap();
        assert_eq!(editor.path(),w("software").as_slice());
        assert_eq!(editor.create_child(&mut hive,&w("Display")),Ok(true));
        assert_eq!(editor.create_child(&mut hive,&w("display")),Ok(false));
        editor.enter(&mut hive,&w("display")).unwrap();
        editor.set_value(&mut hive,&w("Width"),REG_DWORD,&1920u32.to_le_bytes()).unwrap();
        editor.set_value(&mut hive,&w("Blob"),REG_BINARY,&[1,2]).unwrap();
        assert_eq!(editor.value(&hive,0),Ok((&b"width"[..],REG_DWORD,&1920u32.to_le_bytes()[..])));
        assert_eq!(editor.enter(&mut hive,&w("missing")),Err(Error::Missing));
        assert_eq!(editor.path(),w("software\\display").as_slice());
        editor.delete_value(&mut hive,&w("blob")).unwrap();
        assert_eq!(editor.value(&hive,1),Err(Error::NoMoreItems));
        editor.up(&mut hive).unwrap();
        editor.delete_child(&mut hive,&w("DISPLAY")).unwrap();
        assert_eq!(editor.child(&hive,0),Err(Error::NoMoreItems));
        editor.up(&mut hive).unwrap();
        assert!(editor.path().is_empty());
        assert_eq!(editor.delete_child(&mut hive,&w("software")),Err(Error::Denied));
        editor.close(&mut hive).unwrap();
        assert!(hive.handles_empty());
    }
}
