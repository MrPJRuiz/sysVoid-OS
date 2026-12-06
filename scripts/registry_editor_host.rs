//! Hosted controller tests with real registry and desktop renderer modules.
//! Input/Canvas interfaces mirror the kernel boundary; no account credentials.
#[path = "../src/win32_registry.rs"]
mod win32_registry;
mod account_form {
    #[derive(Clone,Copy,PartialEq,Eq,Debug)]
    pub enum Key {Text(u8),Up,Down,PageUp,PageDown,Home,Focus(usize),Tab(bool),Backspace,Clear,Enter,Escape,FinishTest,Applications,Lock}
}
mod account_screen {
    pub trait Canvas {
        fn size(&self)->(usize,usize);
        fn put(&mut self,x:usize,y:usize,rgb:[u8;3]);
        fn get(&self,_x:usize,_y:usize)->Option<[u8;3]>{None}
        fn rect(&mut self,x:usize,y:usize,w:usize,h:usize,color:[u8;3]){
            let (width,height)=self.size();
            for yy in y..y.saturating_add(h).min(height){
                for xx in x..x.saturating_add(w).min(width){self.put(xx,yy,color);}
            }
        }
    }
}
#[path = "../src/ui.rs"]
mod ui;
#[path = "../src/splash.rs"]
mod splash;
#[path = "../src/wall_clock.rs"]
mod wall_clock;
#[path = "../src/registry_panel.rs"]
mod registry_panel;
#[path = "../src/launcher.rs"]
mod launcher;
#[test]
fn registry_launcher_search() {
    use account_form::Key;
    let mut menu=launcher::Menu::new();
    for &b in b"registry"{menu.input(Key::Text(b));}
    assert_eq!(menu.input(Key::Enter),launcher::Action::Launch(launcher::App::Registry));
}
