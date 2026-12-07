//! Checked contiguous supervisor frame spans and uniquely owned typed storage.
use core::{ops::{Deref,DerefMut,Range},ptr::NonNull};

pub const PAGE:usize=4096;

/// Select an aligned contiguous span without crossing the excluded range.
/// The caller commits allocator cursor movement only after a successful search.
pub fn select(range:Range<usize>,excluded:Option<Range<usize>>,bytes:usize)->Option<Range<usize>>{
    if bytes==0||bytes%PAGE!=0||range.start%PAGE!=0||range.end%PAGE!=0{return None;}
    let mut base=range.start;
    let mut end=base.checked_add(bytes)?;
    if let Some(x)=excluded{
        if x.start<x.end&&base<x.end&&x.start<end{
            base=x.end.checked_add(PAGE-1)?&!(PAGE-1);
            end=base.checked_add(bytes)?;
        }
    }
    (base>=range.start&&end<=range.end).then_some(base..end)
}

/// Uniquely owned initialized object in a supervisor-only physical span.
/// The enclosing frame checkpoint may be rewound only after this owner drops.
pub struct FrameOwned<T>{ptr:NonNull<T>,bytes:usize}
impl<T> FrameOwned<T>{
    /// # Safety
    /// The entire span must be writable, identity-mapped, aligned, exclusively
    /// owned by the caller, and valid until this object has been dropped.
    pub unsafe fn initialize(base:usize,bytes:usize,value:T)->Option<Self>{
        if base==0||base%PAGE!=0||bytes==0||bytes%PAGE!=0||bytes<core::mem::size_of::<T>()
            ||core::mem::align_of::<T>()>PAGE||base.checked_add(bytes).is_none(){return None;}
        let ptr=NonNull::new(core::ptr::with_exposed_provenance_mut::<T>(base))?;
        unsafe{core::ptr::write_bytes(ptr.as_ptr().cast::<u8>(),0,bytes);ptr.as_ptr().write(value);}
        Some(Self{ptr,bytes})
    }
    pub fn span(&self)->Range<usize>{let start=self.ptr.as_ptr().addr();start..start+self.bytes}
}
impl<T> Deref for FrameOwned<T>{type Target=T;fn deref(&self)->&T{unsafe{self.ptr.as_ref()}}}
impl<T> DerefMut for FrameOwned<T>{fn deref_mut(&mut self)->&mut T{unsafe{self.ptr.as_mut()}}}
impl<T> Drop for FrameOwned<T>{
    fn drop(&mut self){
        unsafe{
            self.ptr.as_ptr().drop_in_place();
            let raw=self.ptr.as_ptr().cast::<u64>();
            for i in 0..self.bytes/8{raw.add(i).write_volatile(0);}
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn aligned_spans_skip_framebuffer_and_refuse_overflow(){
        assert_eq!(select(0x1000..0x9000,None,0x3000),Some(0x1000..0x4000));
        assert_eq!(select(0x1000..0x9000,Some(0x2fff..0x4100),0x3000),Some(0x5000..0x8000));
        assert_eq!(select(0x1000..0x7000,Some(0x2000..0x4100),0x3000),None);
        assert_eq!(select(0x1000..0x9000,Some(0x4000..0x5000),0x3000),Some(0x1000..0x4000));
        assert_eq!(select(0x1000..0x9000,None,0),None);
        assert_eq!(select(0x1001..0x9000,None,0x1000),None);
        let top=usize::MAX&!(PAGE-1);
        assert_eq!(select(top-PAGE..top,None,PAGE*2),None);
    }
    #[test]fn unique_owner_scrubs_all_pages_on_drop(){
        let layout=std::alloc::Layout::from_size_align(PAGE*3,PAGE).unwrap();
        let ptr=unsafe{std::alloc::alloc(layout)};
        assert!(!ptr.is_null());
        unsafe{ptr.write_bytes(0xa5,PAGE*3);}
        {
            let mut owner=unsafe{FrameOwned::initialize(ptr.expose_provenance(),PAGE*3,[0x79u8;PAGE+9])}.unwrap();
            assert_eq!(owner.span(),ptr.addr()..ptr.addr()+PAGE*3);
            assert_eq!(owner[PAGE+8],0x79);
            owner[PAGE]=0x88;
            assert_eq!(owner[PAGE],0x88);
        }
        assert!(unsafe{core::slice::from_raw_parts(ptr,PAGE*3)}.iter().all(|&x|x==0));
        unsafe{std::alloc::dealloc(ptr,layout);}
    }
}
