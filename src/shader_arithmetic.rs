//! Restricted, side-effect-free LLVM arithmetic evaluator.
//! This is not a shader runtime: exactly one straight-line scalar integer
//! function, no globals, calls, memory, control flow, attributes or flags.
use crate::{shader_bitstream::{self,Event},shader_types::{self,Kind}};
const VALUES:usize=256;
const OPS:usize=128;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Stream(shader_bitstream::Error),Types(shader_types::Error),Unsupported,Shape,Reference,Budget,Arguments}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Op{Add,Sub,Mul,And,Or,Xor}
#[derive(Clone,Copy)]
struct Instruction{op:Op,left:usize,right:usize}
const EMPTY:Instruction=Instruction{op:Op::Add,left:0,right:0};
pub struct Program{width:u32,args:usize,ops:[Instruction;OPS],count:usize,result:usize}
impl Program{
    pub fn width(&self)->u32{self.width}
    pub fn arguments(&self)->usize{self.args}
    pub fn instructions(&self)->usize{self.count}
    pub fn run(&self,args:&[u64])->Result<u64,Error>{
        if args.len()!=self.args{return Err(Error::Arguments);}
        let mask=if self.width==64{u64::MAX}else{(1u64<<self.width)-1};
        let mut values=[0u64;VALUES];for (v,&a) in values[1..1+self.args].iter_mut().zip(args){
            if a&!mask!=0{return Err(Error::Arguments);}*v=a;
        }
        for (i,inst) in self.ops[..self.count].iter().enumerate(){
            let a=values[inst.left];let b=values[inst.right];
            values[1+self.args+i]=(match inst.op{Op::Add=>a.wrapping_add(b),Op::Sub=>a.wrapping_sub(b),Op::Mul=>a.wrapping_mul(b),Op::And=>a&b,Op::Or=>a|b,Op::Xor=>a^b})&mask;
        }
        Ok(values[self.result])
    }
}
struct State{p:Program,version:Option<u64>,function:bool,body:bool,entered:bool,blocks:bool,returned:bool}
impl State{
    fn new(width:u32,args:usize)->Self{Self{p:Program{width,args,ops:[EMPTY;OPS],count:0,result:0},version:None,function:false,body:false,entered:false,blocks:false,returned:false}}
    fn value(&self,delta:u64)->Result<usize,Error>{
        let next=1+self.p.args+self.p.count;
        let id=next.checked_sub(usize::try_from(delta).map_err(|_|Error::Reference)?).ok_or(Error::Reference)?;
        if id==0||id>=next{return Err(Error::Reference);}Ok(id)
    }
    fn event(&mut self,event:Event<'_>)->Result<(),Error>{
        match event{
            Event::Enter{block:12,parent:Some(8)} if self.function&&!self.entered=>{self.body=true;self.entered=true;},
            Event::Enter{block:12,..}=>return Err(Error::Shape),
            Event::Exit{block:12}=>{if !self.body||!self.returned{return Err(Error::Shape);}self.body=false;},
            Event::Enter{block:9|10|11|16,..}=>return Err(Error::Unsupported),
            // Module-level dictionaries do not introduce SSA values or instructions.
            Event::Enter{block:21|22,parent:Some(8)}=>{},
            Event::Enter{block:8|0|13|14|15|17|23|25|26,..}|Event::Exit{..}=>{},
            Event::Enter{..}=>return Err(Error::Unsupported),
            Event::Record(r)=>{
                if r.block==8{
                    if r.blob.is_some(){return Err(Error::Unsupported);}
                    match r.code{
                        1=>{if self.version.is_some()||r.operands.len()!=1||!matches!(r.operands[0],1|2){return Err(Error::Shape);}self.version=Some(r.operands[0]);},
                        8=>{if self.function||self.entered{return Err(Error::Shape);}
                            let skip=if self.version==Some(2){2}else{0};
                            let a=r.operands.get(skip..).ok_or(Error::Shape)?;
                            if a.len()<3||a[1]!=0||a[2]!=0||a.get(4).is_some_and(|&x|x!=0)||a.get(10).is_some_and(|&x|x!=0)||a.get(13).is_some_and(|&x|x!=0)||a.get(14).is_some_and(|&x|x!=0){return Err(Error::Unsupported);}
                            self.function=true;
                        },
                        // Non-value module descriptions only.
                        2|3|5|13|16|17=>{},
                        _=>return Err(Error::Unsupported)
                    }
                }else if r.block==12{
                    if !self.body||self.returned||r.blob.is_some(){return Err(Error::Shape);}
                    match (r.code,r.operands){
                        (1,[1]) if !self.blocks=>self.blocks=true,
                        (2,[a,b,op]) if self.blocks=>{
                            if self.p.count==OPS||1+self.p.args+self.p.count>=VALUES{return Err(Error::Budget);}
                            let op=match op{0=>Op::Add,1=>Op::Sub,2=>Op::Mul,10=>Op::And,11=>Op::Or,12=>Op::Xor,_=>return Err(Error::Unsupported)};
                            let left=self.value(*a)?;let right=self.value(*b)?;
                            self.p.ops[self.p.count]=Instruction{op,left,right};self.p.count+=1;
                        },
                        (10,[a]) if self.blocks=>{self.p.result=self.value(*a)?;self.returned=true;},
                        _=>return Err(Error::Unsupported)
                    }
                }
            }
        }Ok(())
    }
    fn finish(self)->Result<Program,Error>{
        if self.version.is_none()||!self.function||!self.entered||self.body||!self.returned||self.p.result==0{return Err(Error::Shape);}
        Ok(self.p)
    }
}
/// Accept only the explicitly supported pure-function subset. Decode the
/// whole module before returning any executable internal representation.
pub fn compile(bytes:&[u8])->Result<Program,Error>{
    let table=shader_types::inspect(bytes).map_err(Error::Types)?;
    let [f]=table.functions()else{return Err(Error::Unsupported);};
    if f.declaration||f.calling_convention!=0{return Err(Error::Unsupported);}
    let sig=table.signature(*f).ok_or(Error::Shape)?;
    if sig.kind!=(Kind::Function{variadic:false}){return Err(Error::Unsupported);}
    let (&ret,args)=sig.references().split_first().ok_or(Error::Shape)?;
    let Kind::Integer(width)=table.get(ret).ok_or(Error::Shape)?.kind else{return Err(Error::Unsupported);};
    if !matches!(width,8|16|32|64)||args.is_empty()||args.len()>16||args.iter().any(|&a|table.get(a).is_none_or(|t|t.kind!=Kind::Integer(width))){return Err(Error::Unsupported);}
    let mut state=State::new(width,args.len());let mut failure=None;
    shader_bitstream::inspect_events(bytes,|e|{if failure.is_none(){failure=state.event(e).err();}}).map_err(Error::Stream)?;
    if let Some(e)=failure{return Err(e);}state.finish()
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::shader_bitstream::Record;
    fn rec(block:u32,code:u64,operands:&[u64])->Event<'_>{Event::Record(Record{block,code,operands,blob:None})}
    fn start()->State{
        let mut s=State::new(32,2);
        for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[1])]{s.event(e).unwrap();}s
    }
    #[test]fn wrapping_arithmetic_and_relative_operands(){
        let mut s=start();
        for e in [rec(12,2,&[2,1,0]),rec(12,2,&[1,2,12]),rec(12,10,&[1]),Event::Exit{block:12}]{s.event(e).unwrap();}
        let p=s.finish().unwrap();assert_eq!(p.run(&[u32::MAX as u64,2]),Ok(3));assert_eq!(p.run(&[4,7]),Ok(12));
        assert_eq!(p.run(&[u64::MAX,1]),Err(Error::Arguments));assert_eq!(p.run(&[1]),Err(Error::Arguments));
    }
    #[test]fn refuses_unsafe_or_unknown_instruction_shapes(){
        for a in [&[2,1,0,1][..],&[2,1,3],&[2,1,7],&[0,1,0],&[3,1,0]]{
            assert!(start().event(rec(12,2,a)).is_err());
        }
        assert!(start().event(rec(12,11,&[])).is_err());
        assert!(start().event(rec(12,34,&[])).is_err());
        assert!(start().event(Event::Enter{block:11,parent:Some(12)}).is_err());
    }
}
