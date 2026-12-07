//! Allocation-free bounded LLVM bitstream decoding, independent of IR semantics.
//! Format: https://llvm.org/docs/BitCodeFormat.html
//! This does not validate or execute shader instructions.
const MAX_BYTES:usize=1024*1024;
const MAX_DEPTH:usize=12;
const MAX_ABBREVS:usize=32;
const MAX_GLOBAL:usize=96;
const MAX_OPS:usize=24;
const MAX_VALUES:usize=4096;
const MAX_RECORDS:usize=65536;
const MAX_BLOCKS:usize=8192;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Magic,Length,Bounds,Overflow,Width,Depth,Block,Abbrev,Record,Budget}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Stats{pub blocks:usize,pub records:usize,pub operands:usize,pub abbreviations:usize,pub modules:usize}
pub struct Record<'a>{pub block:u32,pub code:u64,pub operands:&'a[u64],pub blob:Option<&'a[u8]>}
pub enum Event<'a>{Enter{block:u32,parent:Option<u32>},Record(Record<'a>),Exit{block:u32}}
struct Bits<'a>{bytes:&'a[u8],pos:usize,end:usize}
impl<'a> Bits<'a>{
    fn fixed(&mut self,n:u32)->Result<u64,Error>{
        if n>64{return Err(Error::Width);}
        let end=self.pos.checked_add(n as usize).ok_or(Error::Overflow)?;
        if end>self.end{return Err(Error::Bounds);}
        let mut value=0u64;let mut shift=0;
        while self.pos<end{
            let offset=self.pos%8;let take=(8-offset).min(end-self.pos);
            let bits=(self.bytes[self.pos/8]as u64>>offset)&((1u64<<take)-1);
            value|=bits<<shift;self.pos+=take;shift+=take;
        }
        Ok(value)
    }
    fn vbr(&mut self,n:u32)->Result<u64,Error>{
        if !(2..=32).contains(&n){return Err(Error::Width);}
        let flag=1u64<<(n-1);let mut shift=0;let mut out=0;
        loop{
            let group=self.fixed(n)?;let payload=group&(flag-1);
            if shift>=64||payload>u64::MAX>>shift{return Err(Error::Overflow);}
            out|=payload<<shift;
            if group&flag==0{return Ok(out);}
            shift+=n-1;
        }
    }
    fn align(&mut self)->Result<(),Error>{
        let next=self.pos.checked_add(31).ok_or(Error::Overflow)?&!31;
        if next>self.end{return Err(Error::Bounds);}
        self.pos=next;Ok(())
    }
    fn blob(&mut self,count:usize)->Result<&'a [u8],Error>{
        self.align()?;let start=self.pos/8;
        let end=start.checked_add(count).ok_or(Error::Overflow)?;
        self.pos=end.checked_mul(8).ok_or(Error::Overflow)?;
        if self.pos>self.end{return Err(Error::Bounds);}
        self.align()?;Ok(&self.bytes[start..end])
    }
}
#[derive(Clone,Copy)]
enum Op{Literal(u64),Fixed(u32),Vbr(u32),Char6,Array,Blob}
const EMPTY_OP:Op=Op::Literal(0);
#[derive(Clone,Copy)]
struct Abbrev{ops:[Op;MAX_OPS],count:usize}
const EMPTY_ABBREV:Abbrev=Abbrev{ops:[EMPTY_OP;MAX_OPS],count:0};
#[derive(Clone,Copy)]
struct Global{block:u32,abbrev:Abbrev}
const EMPTY_GLOBAL:Global=Global{block:0,abbrev:EMPTY_ABBREV};
fn as_usize(n:u64)->Result<usize,Error>{usize::try_from(n).map_err(|_|Error::Overflow)}
fn as_u32(n:u64)->Result<u32,Error>{u32::try_from(n).map_err(|_|Error::Overflow)}
fn abbreviation(bits:&mut Bits<'_>)->Result<Abbrev,Error>{
    let count=as_usize(bits.vbr(5)?)?;
    if count==0||count>MAX_OPS{return Err(Error::Abbrev);}
    let mut a=EMPTY_ABBREV;a.count=count;
    for i in 0..count{
        a.ops[i]=if bits.fixed(1)?==1{Op::Literal(bits.vbr(8)?)}else{
            match bits.fixed(3)?{
                1=>{let n=as_u32(bits.vbr(5)?)?;if n>32{return Err(Error::Width);}Op::Fixed(n)}
                2=>{let n=as_u32(bits.vbr(5)?)?;if n==0{Op::Literal(0)}else{if !(2..=32).contains(&n){return Err(Error::Width);}Op::Vbr(n)}}
                3=>Op::Array,4=>Op::Char6,5=>Op::Blob,_=>return Err(Error::Abbrev)
            }
        };
    }
    for i in 0..count{
        match a.ops[i]{
            Op::Array if i==0||i+2!=count||!matches!(a.ops[i+1],Op::Fixed(_)|Op::Vbr(_)|Op::Char6)=>return Err(Error::Abbrev),
            Op::Blob if i==0||i+1!=count=>return Err(Error::Abbrev),
            _=>{}
        }
    }
    Ok(a)
}
fn scalar(bits:&mut Bits<'_>,op:Op)->Result<u64,Error>{
    Ok(match op{
        Op::Literal(v)=>v,Op::Fixed(n)=>bits.fixed(n)?,Op::Vbr(n)=>bits.vbr(n)?,
        Op::Char6=>{let n=bits.fixed(6)?;match n{0..=25=>(b'a' as u64)+n,26..=51=>(b'A' as u64)+n-26,52..=61=>(b'0' as u64)+n-52,62=>(b'.' as u64),_=>(b'_' as u64)}},
        _=>return Err(Error::Abbrev)
    })
}
struct Decoder{
    global:[Global;MAX_GLOBAL],globals:usize,
    values:[u64;MAX_VALUES],stats:Stats
}
impl Decoder{
    fn new()->Self{Self{global:[EMPTY_GLOBAL;MAX_GLOBAL],globals:0,values:[0;MAX_VALUES],stats:Stats::default()}}
    fn block(&mut self,bits:&mut Bits<'_>,id:Option<u32>,width:u32,depth:usize,visit:&mut impl FnMut(Event<'_>))->Result<(),Error>{
        if depth>MAX_DEPTH{return Err(Error::Depth);}
        if !(2..=16).contains(&width){return Err(Error::Width);}
        let mut local=[EMPTY_ABBREV;MAX_ABBREVS];let mut count=0;
        for g in &self.global[..self.globals]{
            if Some(g.block)==id{
                if count==MAX_ABBREVS{return Err(Error::Budget);}
                local[count]=g.abbrev;count+=1;
            }
        }
        let mut target=None;
        while bits.pos<bits.end{
            let entry=bits.fixed(width)?;
            match entry{
                0=>{
                    if id.is_none(){return Err(Error::Block);}
                    bits.align()?;
                    return if bits.pos==bits.end{Ok(())}else{Err(Error::Block)};
                }
                1=>{
                    if id==Some(0){return Err(Error::Block);}
                    let child=as_u32(bits.vbr(8)?)?;
                    let child_width=as_u32(bits.vbr(4)?)?;
                    bits.align()?;
                    let words=as_usize(bits.fixed(32)?)?;
                    let end=bits.pos.checked_add(words.checked_mul(32).ok_or(Error::Overflow)?).ok_or(Error::Overflow)?;
                    if words==0||end>bits.end{return Err(Error::Block);}
                    self.stats.blocks+=1;
                    if self.stats.blocks>MAX_BLOCKS{return Err(Error::Budget);}
                    if child==8&&id.is_none(){self.stats.modules+=1;}
                    let parent_end=bits.end;bits.end=end;
                    visit(Event::Enter{block:child,parent:id});
                    self.block(bits,Some(child),child_width,depth+1,visit)?;
                    visit(Event::Exit{block:child});
                    if bits.pos!=end{return Err(Error::Block);}
                    bits.end=parent_end;
                }
                2=>{
                    if id.is_none(){return Err(Error::Abbrev);}
                    let a=abbreviation(bits)?;
                    self.stats.abbreviations+=1;
                    if self.stats.abbreviations>MAX_RECORDS{return Err(Error::Budget);}
                    if id==Some(0){
                        let block=target.ok_or(Error::Abbrev)?;
                        if self.globals==MAX_GLOBAL{return Err(Error::Budget);}
                        self.global[self.globals]=Global{block,abbrev:a};self.globals+=1;
                    }else{
                        if count==MAX_ABBREVS||count+4>=1usize<<width{return Err(Error::Budget);}
                        local[count]=a;count+=1;
                    }
                }
                _=>{
                    let block=id.ok_or(Error::Record)?;
                    let (code,n,blob)=if entry==3{
                        let code=bits.vbr(6)?;
                        let n=as_usize(bits.vbr(6)?)?;
                        if n>MAX_VALUES{return Err(Error::Budget);}
                        for value in &mut self.values[..n]{*value=bits.vbr(6)?;}
                        (code,n,None)
                    }else{
                        let a=*local.get(as_usize(entry-4)?).filter(|_|entry-4<count as u64).ok_or(Error::Abbrev)?;
                        let code=scalar(bits,a.ops[0])?;
                        let mut n:usize=0;let mut blob=None;let mut i=1;
                        while i<a.count{
                            match a.ops[i]{
                                Op::Array=>{
                                    let len=as_usize(bits.vbr(6)?)?;
                                    let end=n.checked_add(len).ok_or(Error::Overflow)?;
                                    if end>MAX_VALUES{return Err(Error::Budget);}
                                    for value in &mut self.values[n..end]{*value=scalar(bits,a.ops[i+1])?;}
                                    n=end;i+=1;
                                }
                                Op::Blob=>{
                                    let len=as_usize(bits.vbr(6)?)?;
                                    blob=Some(bits.blob(len)?);
                                }
                                op=>{
                                    if n==MAX_VALUES{return Err(Error::Budget);}
                                    self.values[n]=scalar(bits,op)?;n+=1;
                                }
                            }
                            i+=1;
                        }
                        (code,n,blob)
                    };
                    self.stats.records+=1;
                    if self.stats.records>MAX_RECORDS{return Err(Error::Budget);}
                    self.stats.operands=self.stats.operands.checked_add(n).ok_or(Error::Overflow)?;
                    if self.stats.operands>MAX_BYTES*2{return Err(Error::Budget);}
                    if block==0&&code==1{
                        if n!=1||blob.is_some(){return Err(Error::Record);}
                        target=Some(as_u32(self.values[0])?);
                    }
                    visit(Event::Record(Record{block,code,operands:&self.values[..n],blob}));
                }
            }
        }
        if id.is_none(){Ok(())}else{Err(Error::Block)}
    }
}
/// Callers must discard tentative visitor output if decoding fails. No decoded
/// record is executable; this layer interprets only bitstream syntax.
pub fn inspect(bytes:&[u8],mut visit:impl FnMut(Record<'_>))->Result<Stats,Error>{
    inspect_events(bytes,|event|if let Event::Record(record)=event{visit(record);})
}
pub fn inspect_events(bytes:&[u8],mut visit:impl FnMut(Event<'_>))->Result<Stats,Error>{
    if bytes.len()<4||bytes.len()>MAX_BYTES||bytes.len()%4!=0{return Err(Error::Length);}
    if &bytes[..4]!=b"BC\xc0\xde"{return Err(Error::Magic);}
    let mut bits=Bits{bytes,pos:32,end:bytes.len()*8};
    let mut decoder=Decoder::new();decoder.block(&mut bits,None,2,0,&mut visit)?;
    if decoder.stats.modules!=1{return Err(Error::Block);}
    Ok(decoder.stats)
}

// Minimal synthetic MODULE block containing one unabbreviated record.
pub fn qualification()->bool{
    let mut bytes=[66u8,67,192,222,33,12,0,0,1,0,0,0,11,130,0,0];
    let mut verified=false;
    let result=inspect(&bytes,|r|{verified=r.block==8&&r.code==1&&r.operands==[1]&&r.blob.is_none();});
    if !verified||!result.is_ok_and(|s|s.modules==1&&s.records==1){return false;}
    bytes[8]=2;
    inspect(&bytes,|_|{}).is_err()
}
#[cfg(test)]
mod tests{
    use super::*;
    // Small independent writer for synthetic syntax tests, not an IR compiler.
    struct Writer{data:Vec<u8>,pos:usize}
    impl Writer{
        fn new()->Self{Self{data:b"BC\xc0\xde".to_vec(),pos:32}}
        fn fixed(&mut self,v:u64,n:u32){for i in 0..n{if self.pos/8==self.data.len(){self.data.push(0);}self.data[self.pos/8]|=(((v>>i)&1)as u8)<<(self.pos%8);self.pos+=1;}}
        fn vbr(&mut self,mut v:u64,n:u32){let flag=1<<(n-1);loop{let more=v>=flag;self.fixed(v&(flag-1)|if more{flag}else{0},n);v>>=n-1;if !more{break;}}}
        fn align(&mut self){while self.pos%32!=0{self.fixed(0,1);}}
        fn enter(&mut self,old:u32,id:u32,width:u32)->usize{self.fixed(1,old);self.vbr(id as u64,8);self.vbr(width as u64,4);self.align();let at=self.pos/8;self.fixed(0,32);at}
        fn end(&mut self,at:usize,width:u32){self.fixed(0,width);self.align();let words=((self.data.len()-at-4)/4)as u32;self.data[at..at+4].copy_from_slice(&words.to_le_bytes());}
        fn record(&mut self,width:u32,code:u64,args:&[u64]){self.fixed(3,width);self.vbr(code,6);self.vbr(args.len()as u64,6);for &v in args{self.vbr(v,6);}}
        fn literal(&mut self,v:u64){self.fixed(1,1);self.vbr(v,8);}
        fn op(&mut self,encoding:u64,width:Option<u64>){self.fixed(0,1);self.fixed(encoding,3);if let Some(w)=width{self.vbr(w,5);}}
    }
    fn fixture()->Vec<u8>{
        let mut w=Writer::new();
        let m=w.enter(2,8,3);
        let b=w.enter(3,0,2);w.record(2,1,&[12]);w.fixed(2,2);w.vbr(2,5);w.literal(7);w.op(2,Some(6));w.end(b,2);
        let f=w.enter(3,12,3);w.fixed(4,3);w.vbr(12345,6);
        w.fixed(2,3);w.vbr(3,5);w.literal(8);w.op(3,None);w.op(4,None);
        w.fixed(5,3);w.vbr(3,6);for v in [0,26,63]{w.fixed(v,6);}
        w.fixed(2,3);w.vbr(2,5);w.literal(9);w.op(5,None);
        w.fixed(6,3);w.vbr(3,6);w.align();for v in [1,2,3]{w.fixed(v,8);}w.align();
        w.record(3,10,&[0,u64::MAX]);w.end(f,3);w.end(m,3);w.data
    }
    #[test]fn native_syntax_probe(){assert!(qualification());}
    #[test]fn decodes_inherited_local_array_char6_blob_and_vbr(){
        let b=fixture();let mut seen=0;
        let s=inspect(&b,|r|match (r.block,r.code){
            (0,1)=>assert_eq!(r.operands,&[12]),
            (12,7)=>{assert_eq!(r.operands,&[12345]);seen+=1;}
            (12,8)=>{assert_eq!(r.operands,&[97,65,95]);seen+=1;}
            (12,9)=>{assert_eq!(r.blob,Some(&[1,2,3][..]));seen+=1;}
            (12,10)=>{assert_eq!(r.operands,&[0,u64::MAX]);seen+=1;}
            _=>panic!("unexpected record")
        }).unwrap();
        assert_eq!((s.modules,s.blocks,s.records,s.abbreviations,seen),(1,3,5,3,4));
    }
    #[test]fn rejects_all_truncations_and_invalid_spans(){
        let b=fixture();for n in 0..b.len(){assert!(inspect(&b[..n],|_|{}).is_err());}
        let mut x=b.clone();x[8..12].copy_from_slice(&u32::MAX.to_le_bytes());assert!(inspect(&x,|_|{}).is_err());
        let mut x=b.clone();x[0]=0;assert_eq!(inspect(&x,|_|{}),Err(Error::Magic));
        for i in 0..b.len(){let mut x=b.clone();x[i]^=0xff;let _=inspect(&x,|_|{});}
    }
    #[test]fn limits_depth_and_operand_count(){
        let mut w=Writer::new();let mut stack=Vec::new();for i in 0..MAX_DEPTH+1{stack.push(w.enter(if i==0{2}else{3},8,3));}
        for at in stack.into_iter().rev(){w.end(at,3);}assert_eq!(inspect(&w.data,|_|{}),Err(Error::Depth));
        let mut w=Writer::new();let at=w.enter(2,8,3);w.fixed(3,3);w.vbr(1,6);w.vbr((MAX_VALUES+1)as u64,6);w.end(at,3);
        assert_eq!(inspect(&w.data,|_|{}),Err(Error::Budget));
    }
}
