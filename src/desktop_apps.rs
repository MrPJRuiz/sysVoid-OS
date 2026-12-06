//! Keyboard application catalog and trusted shell window presentation.
use crate::{account_form::Key,account_screen::Canvas,ui};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Action{None,Install,Launch,Close,Lock}
pub fn action(key:Key,installed:bool,admin:bool)->Action{
    match key{
        Key::Escape|Key::Applications=>Action::Close,
        Key::Lock=>Action::Lock,
        Key::Text(b'i'|b'I') if !installed&&admin=>Action::Install,
        Key::Enter if installed=>Action::Launch,
        _=>Action::None
    }
}
pub fn render(c:&mut impl Canvas,installed:bool,admin:bool,message:&[u8]){
    let(w,h)=c.size();if w<1920||h<1080{return;}
    let x=(w-920)/2;let y=180;
    ui::rounded(c,x,y,920,600,18,ui::PAPER);
    ui::label(c,x+32,y+25,b"Windows Applications",28,ui::INK,840);
    ui::label(c,x+32,y+90,b"sysVoid GUI Demo",24,ui::INK,840);
    ui::label(c,x+32,y+145,b"Original, offline, locally verified PE application",18,ui::MUTED,840);
    ui::label(c,x+32,y+205,if installed{b"Installed"}else{b"Not installed"},20,ui::TEAL,840);
    ui::label(c,x+32,y+265,if installed{b"Enter: launch"}else if admin{b"I: install trusted demo"}else{b"Administrator installation required"},20,ui::INK,840);
    ui::label(c,x+32,y+325,b"Esc: return to desktop    F2: lock",18,ui::MUTED,840);
    ui::label(c,x+32,y+390,message,18,ui::TEAL,840);
}
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub struct Placement{pub x:usize,pub y:usize,pub scale:usize}
impl Placement{
    pub const fn new()->Self{Self{x:400,y:260,scale:8}}
    pub fn input(&mut self,key:Key)->bool{
        let old=*self;
        match key{
            Key::Up=>self.y=self.y.saturating_sub(32).max(96),
            Key::Down=>self.y=(self.y+32).min(512),
            Key::Tab(false)=>self.x=(self.x+32).min(960),
            Key::Tab(true)=>self.x=self.x.saturating_sub(32).max(96),
            Key::PageUp=>self.scale=(self.scale+2).min(12),
            Key::PageDown=>self.scale=self.scale.saturating_sub(2).max(4),
            Key::Home=>*self=Self::new(),
            _=>{}
        }
        old!=*self
    }
    pub fn paint(&self,c:&mut impl Canvas,pixels:&[u32])->bool{
        let (w,h)=c.size();let side=32*self.scale;
        if pixels.len()!=4096||self.x+side+16>w||self.y+side+100>=h.saturating_sub(72){return false;}
        ui::rounded(c,self.x,self.y,side+16,side+100,8,[38,52,67]);
        ui::label(c,self.x+8,self.y+5,b"sysVoid GUI Demo",18,ui::PAPER,side);
        for yy in 0..32{for xx in 0..32{
            let v=pixels[yy*64+xx];
            c.rect(self.x+8+xx*self.scale,self.y+48+yy*self.scale,self.scale,self.scale,[v as u8,(v>>8)as u8,(v>>16)as u8]);
        }}
        ui::label(c,self.x+8,self.y+side+50,b"B: color  Esc: close",14,ui::PAPER,side);
        ui::label(c,700,h-49,b"GUI Demo (running)",18,ui::PAPER,300);
        c.rect(700,h-7,220,3,[140,192,185]);true
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn install_authority_and_bounded_window_controls(){
        assert_eq!(action(Key::Text(b'i'),false,false),Action::None);
        assert_eq!(action(Key::Text(b'i'),false,true),Action::Install);
        assert_eq!(action(Key::Enter,false,true),Action::None);
        assert_eq!(action(Key::Enter,true,false),Action::Launch);
        assert_eq!(action(Key::Lock,true,false),Action::Lock);
        let mut p=Placement::new();assert!(p.input(Key::Up));assert_eq!(p.y,228);
        assert!(p.input(Key::PageUp));assert_eq!(p.scale,10);
        for _ in 0..100{p.input(Key::Up);p.input(Key::PageUp);p.input(Key::Tab(true));}
        assert_eq!(p,Placement{x:96,y:96,scale:12});p.input(Key::Home);assert_eq!(p,Placement::new());
    }
}
