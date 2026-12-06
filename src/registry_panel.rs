//! Native keyboard-driven Registry Editor preview. No guest-supplied identity.
use crate::{account_form::Key, account_screen::Canvas, ui,
    win32_registry::{Hive,Principal,REG_DWORD,REG_SZ,REG_BINARY,editor::Editor}};
type Result<T>=core::result::Result<T,&'static [u8]>;
#[derive(Clone,Copy,PartialEq,Eq)]
pub enum Action {Redraw,Save,Close}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Mode {Browse,Create,SetName,SetData,DeleteKey,DeleteValue}
pub struct Panel {
    uid:u32,hive:Hive,editor:Editor,values:bool,row:usize,mode:Mode,
    input:[u8;96],len:usize,name:[u16;96],name_len:usize,
    dirty:bool,message:&'static [u8],
}
impl Panel {
    pub fn new(uid:u32,task:u64,mut hive:Hive)->Result<Self> {
        let editor=Editor::new(&mut hive,Principal{uid,task}).map_err(|_| &b"registry editor refused"[..])?;
        Ok(Self{uid,hive,editor,values:false,row:0,mode:Mode::Browse,input:[0;96],len:0,
            name:[0;96],name_len:0,dirty:false,message:b"Ready"})
    }
    pub fn owner(&self)->u32{self.uid}
    fn count(&self)->usize {
        (0..32).take_while(|&i|if self.values {self.editor.value(&self.hive,i).is_ok()}else{self.editor.child(&self.hive,i).is_ok()}).count()
    }
    fn selected(&self)->Option<([u16;96],usize)> {
        let label=if self.values {self.editor.value(&self.hive,self.row).ok()?.0}else{self.editor.child(&self.hive,self.row).ok()?};
        let mut out=[0;96];for (i,&b) in label.iter().enumerate(){out[i]=u16::from(b);}
        Some((out,label.len()))
    }
    fn clear(&mut self){self.input.fill(0);self.len=0;}
    fn begin(&mut self,mode:Mode){self.clear();self.mode=mode;self.message=b"";}
    fn changed(&mut self,ok:bool){
        if ok{self.dirty=true;self.message=b"Updated in memory. Press S to save.";}else{self.message=b"Registry operation refused.";}
        self.mode=Mode::Browse;self.clear();self.row=self.row.min(self.count().saturating_sub(1));
    }
    pub fn input(&mut self,key:Key)->Action {
        if self.mode!=Mode::Browse {
            match key {
                Key::Escape=>{self.mode=Mode::Browse;self.clear();self.message=b"Cancelled";}
                Key::Backspace if self.len>0=>{self.len-=1;self.input[self.len]=0;}
                Key::Text(b) if self.len<96 && (b.is_ascii_alphanumeric() || b"_.- ".contains(&b))=>{
                    self.input[self.len]=b;self.len+=1;
                }
                Key::Enter=>{
                    let mut units=[0u16;96];for i in 0..self.len{units[i]=u16::from(self.input[i]);}
                    let n=self.len;
                    match self.mode {
                        Mode::Create=>{let ok=self.editor.create_child(&mut self.hive,&units[..n]).is_ok();self.changed(ok);}
                        Mode::SetName=>{self.name=units;self.name_len=n;self.begin(Mode::SetData);}
                        Mode::SetData=>{
                            let mut value=Some(0u32);
                            if n==0{value=None;}
                            for &b in &self.input[..n] {
                                value=value.and_then(|v|if b.is_ascii_digit(){v.checked_mul(10)?.checked_add(u32::from(b-b'0'))}else{None});
                            }
                            let ok=value.is_some_and(|v|self.editor.set_value(&mut self.hive,&self.name[..self.name_len],REG_DWORD,&v.to_le_bytes()).is_ok());
                            self.changed(ok);
                        }
                        Mode::DeleteKey|Mode::DeleteValue=>{
                            if &self.input[..n]==b"DELETE" {
                                let ok=if self.mode==Mode::DeleteKey {
                                    self.editor.delete_child(&mut self.hive,&self.name[..self.name_len]).is_ok()
                                }else{self.editor.delete_value(&mut self.hive,&self.name[..self.name_len]).is_ok()};
                                self.changed(ok);
                            }else{self.mode=Mode::Browse;self.clear();self.message=b"Deletion cancelled";}
                        }
                        Mode::Browse=>{}
                    }
                }
                _=>{}
            }
            return Action::Redraw;
        }
        match key {
            Key::Escape=>return Action::Close,
            Key::Tab(_)=>{self.values=!self.values;self.row=0;}
            Key::Up=>self.row=self.row.saturating_sub(1),
            Key::Down=>self.row=(self.row+1).min(self.count().saturating_sub(1)),
            Key::PageUp=>self.row=self.row.saturating_sub(12),
            Key::PageDown=>self.row=(self.row+12).min(self.count().saturating_sub(1)),
            Key::Backspace=>{if self.editor.up(&mut self.hive).is_ok(){self.row=0;self.values=false;}},
            Key::Enter if !self.values=>{
                if let Some((name,n))=self.selected(){if self.editor.enter(&mut self.hive,&name[..n]).is_ok(){self.row=0;}}
            }
            Key::Text(b'n'|b'N')=>self.begin(Mode::Create),
            Key::Text(b'e'|b'E')=>self.begin(Mode::SetName),
            Key::Text(b'd'|b'D')=>{
                if let Some((name,n))=self.selected(){self.name=name;self.name_len=n;self.begin(if self.values{Mode::DeleteValue}else{Mode::DeleteKey});}
            }
            Key::Text(b's'|b'S')=>return Action::Save,
            _=>{}
        }
        Action::Redraw
    }
    pub fn snapshot(&self,out:&mut [u8])->Result<usize>{
        self.hive.encode_snapshot(out).map_err(|_| &b"registry snapshot refused"[..])
    }
    pub fn saved(&mut self,ok:bool){
        if ok{self.dirty=false;self.message=b"Saved to disk.";}else{self.message=b"Save failed. Changes not confirmed durable.";}
    }
    pub fn close(mut self)->Result<()>{
        self.editor.close(&mut self.hive).map_err(|_| &b"registry editor cleanup failed"[..])
    }
    pub fn render(&self,c:&mut impl Canvas){
        let(w,h)=c.size();if w<1920||h<1080{return;}
        let x=(w-1440)/2;let y=(h-830)/2;
        ui::rounded(c,x,y,1440,830,16,ui::PAPER);
        ui::label(c,x+32,y+20,b"Registry Editor",28,ui::INK,1000);
        ui::label(c,x+1260,y+26,if self.dirty{b"Unsaved"}else{b"Private hive"},16,ui::MUTED,150);
        let mut path=[0;120];let prefix=b"HKEY_CURRENT_USER";
        path[..prefix.len()].copy_from_slice(prefix);
        let mut n=prefix.len();for &u in self.editor.path(){if n==prefix.len(){path[n]=92;n+=1;}path[n]=u as u8;n+=1;}
        ui::rounded(c,x+32,y+78,1376,54,8,ui::SIDE);
        ui::label(c,x+50,y+89,&path[..n],20,ui::INK,1330);
        for (values,l,t) in [(false,x+32,b"Subkeys" as &[u8]),(true,x+480,b"Values") ] {
            ui::rounded(c,l,y+150,if values{928}else{424},50,8,if self.values==values{ui::SELECT}else{ui::SIDE});
            ui::label(c,l+20,y+160,t,20,ui::INK,380);
            let first=if self.values==values {self.row/12*12}else{0};
            for row in 0..12 {
                let i=first+row;let yy=y+210+row*39;
                if self.values==values && self.row==i {ui::rounded(c,l,yy,if values{928}else{424},36,5,ui::SELECT);}
                if values {
                    if let Ok((name,kind,data))=self.editor.value(&self.hive,i) {
                        ui::label(c,l+12,yy,if name.is_empty(){b"(Default)"}else{name},18,ui::INK,280);
                        let typ=match kind{REG_DWORD=>b"DWORD" as &[u8],REG_SZ=>b"String",REG_BINARY=>b"Binary",_=>b"Unknown"};
                        ui::label(c,l+310,yy,typ,18,ui::MUTED,100);
                        let mut buf=[0;128];let mut n=0;
                        if kind==REG_DWORD && data.len()==4 {
                            let value=u32::from_le_bytes(data.try_into().unwrap());
                            let hex=b"0123456789ABCDEF";buf[..2].copy_from_slice(b"0x");
                            for i in 0..8 {buf[2+i]=hex[((value>>(28-i*4))&15) as usize];}n=10;
                        }else if kind==REG_SZ {
                            for pair in data.chunks_exact(2).take(127){let u=u16::from_le_bytes([pair[0],pair[1]]);if u==0{break;}buf[n]=if (32..127).contains(&u){u as u8}else{b'?'};n+=1;}
                        }else{
                            let hex=b"0123456789ABCDEF";for &b in data.iter().take(32){buf[n]=hex[(b>>4)as usize];buf[n+1]=hex[(b&15)as usize];buf[n+2]=b' ';n+=3;}
                        }
                        ui::label(c,l+440,yy,&buf[..n],18,ui::INK,460);
                    }
                }else if let Ok(name)=self.editor.child(&self.hive,i){
                    ui::folder(c,l+8,yy+4,22);ui::label(c,l+42,yy,name,18,ui::INK,365);
                }
            }
        }
        ui::label(c,x+32,y+693,b"Tab: pane   Up/Down: select   Enter: open   Backspace: parent",16,ui::MUTED,1370);
        ui::label(c,x+32,y+729,b"N: new key   E: set DWORD   D: delete   S: save   Esc: close/discard",16,ui::INK,1370);
        ui::label(c,x+32,y+770,self.message,16,ui::TEAL,1370);
        if self.mode!=Mode::Browse {
            ui::rounded(c,x+330,y+295,780,220,16,ui::SIDE);
            let prompt=match self.mode{Mode::Create=>b"New key name" as &[u8],Mode::SetName=>b"DWORD value name (empty for default)",Mode::SetData=>b"DWORD value (decimal)",_=>b"Type DELETE to confirm selected item"};
            ui::label(c,x+360,y+315,prompt,24,ui::INK,720);
            ui::rounded(c,x+360,y+370,720,55,8,ui::PAPER);
            ui::label(c,x+380,y+382,&self.input[..self.len],20,ui::INK,680);
            ui::label(c,x+360,y+450,b"Enter: confirm   Esc: cancel",16,ui::MUTED,720);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyboard_workflow_and_confirmation() {
        let mut panel=Panel::new(1000,1,Hive::new(1000).unwrap()).unwrap();
        panel.input(Key::Enter);
        panel.input(Key::Text(b'n'));
        for &b in b"Display"{panel.input(Key::Text(b));}
        panel.input(Key::Enter);
        panel.input(Key::Enter);
        panel.input(Key::Text(b'e'));
        for &b in b"Width"{panel.input(Key::Text(b));}
        panel.input(Key::Enter);
        for &b in b"1920"{panel.input(Key::Text(b));}
        panel.input(Key::Enter);
        panel.input(Key::Tab(false));
        assert_eq!(panel.editor.value(&panel.hive,0),Ok((&b"width"[..],REG_DWORD,&1920u32.to_le_bytes()[..])));
        panel.input(Key::Text(b'd'));
        panel.input(Key::Escape);
        assert!(panel.editor.value(&panel.hive,0).is_ok());
        let mut raw=[0;crate::win32_registry::MAX_SNAPSHOT];
        assert!(panel.input(Key::Text(b's'))==Action::Save);
        let n=panel.snapshot(&mut raw).unwrap();
        panel.saved(true);
        assert!(!panel.dirty);
        let mut hive=Hive::decode_snapshot(1000,&raw[..n]).unwrap();
        let p=Principal{uid:1000,task:2};
        let path:Vec<u16>="Software\\Display".encode_utf16().collect();
        let (key,_)=hive.open(p,crate::win32_registry::HKCU,&path,1,false).unwrap();
        let mut data=[0;4];
        let name:Vec<u16>="Width".encode_utf16().collect();
        hive.query(p,key,&name,Some(&mut data)).unwrap();
        assert_eq!(data,1920u32.to_le_bytes());
        panel.input(Key::Text(b'd'));
        for &b in b"DELETE"{panel.input(Key::Text(b));}
        panel.input(Key::Enter);
        assert!(panel.editor.value(&panel.hive,0).is_err());
        panel.close().unwrap();
    }
}
