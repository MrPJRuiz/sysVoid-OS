//! Restricted, side-effect-free LLVM arithmetic evaluator.
//! This is not a shader runtime: exactly one straight-line homogeneous scalar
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
pub struct Program{width:u32,float:bool,args:usize,constants:[u64;VALUES],constant_count:usize,ops:[Instruction;OPS],count:usize,result:usize}
impl Program{
    pub fn width(&self)->u32{self.width}
    pub fn is_float(&self)->bool{self.float}
    pub fn constants(&self)->usize{self.constant_count}
    pub fn arguments(&self)->usize{self.args}
    pub fn instructions(&self)->usize{self.count}
    pub fn run(&self,args:&[u64])->Result<u64,Error>{
        if args.len()!=self.args{return Err(Error::Arguments);}
        let mask=if self.width==64{u64::MAX}else{(1u64<<self.width)-1};
        let mut values=[0u64;VALUES];for (v,&a) in values[1..1+self.args].iter_mut().zip(args){
            if a&!mask!=0||self.float&&!f32::from_bits(a as u32).is_finite(){return Err(Error::Arguments);}*v=a;
        }
        let base=1+self.args+self.constant_count;
        values[1+self.args..base].copy_from_slice(&self.constants[..self.constant_count]);
        for (i,inst) in self.ops[..self.count].iter().enumerate(){
            let a=values[inst.left];let b=values[inst.right];
            values[base+i]=if self.float{
                let a=f32::from_bits(a as u32);let b=f32::from_bits(b as u32);
                let v=match inst.op{Op::Add=>a+b,Op::Sub=>a-b,Op::Mul=>a*b,_=>return Err(Error::Unsupported)};
                if !v.is_finite(){return Err(Error::Unsupported);}u64::from(v.to_bits())
            }else{(match inst.op{Op::Add=>a.wrapping_add(b),Op::Sub=>a.wrapping_sub(b),Op::Mul=>a.wrapping_mul(b),Op::And=>a&b,Op::Or=>a|b,Op::Xor=>a^b})&mask};
        }
        Ok(values[self.result])
    }
}
struct State{p:Program,version:Option<u64>,function:bool,body:bool,entered:bool,blocks:bool,returned:bool,type_id:u16,const_active:bool,const_typed:bool,const_seen:bool}
impl State{
    fn new(width:u32,args:usize)->Self{Self{p:Program{width,float:false,args,constants:[0;VALUES],constant_count:0,ops:[EMPTY;OPS],count:0,result:0},version:None,function:false,body:false,entered:false,blocks:false,returned:false,type_id:0,const_active:false,const_typed:false,const_seen:false}}
    fn value(&self,delta:u64)->Result<usize,Error>{
        let next=1+self.p.args+self.p.constant_count+self.p.count;
        let id=next.checked_sub(usize::try_from(delta).map_err(|_|Error::Reference)?).ok_or(Error::Reference)?;
        if id==0||id>=next{return Err(Error::Reference);}Ok(id)
    }
    fn event(&mut self,event:Event<'_>)->Result<(),Error>{
        match event{
            Event::Enter{block:12,parent:Some(8)} if self.function&&!self.entered=>{self.body=true;self.entered=true;},
            Event::Enter{block:12,..}=>return Err(Error::Shape),
            Event::Exit{block:12}=>{if !self.body||!self.returned{return Err(Error::Shape);}self.body=false;},
            Event::Enter{block:11,parent:Some(12)} if self.body&&self.blocks&&!self.returned&&self.p.count==0&&!self.const_seen=>{self.const_active=true;self.const_seen=true;},
            Event::Exit{block:11}=>{if !self.const_active||!self.const_typed{return Err(Error::Shape);}self.const_active=false;},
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
                }else if r.block==11{
                    if !self.const_active||r.blob.is_some(){return Err(Error::Shape);}
                    if let (1,[id])=(r.code,r.operands){if *id!=u64::from(self.type_id){return Err(Error::Unsupported);}self.const_typed=true;return Ok(());}
                    if !self.const_typed||1+self.p.args+self.p.constant_count>=VALUES{return Err(Error::Budget);}
                    let value=match (r.code,r.operands,self.p.float){
                        (2,[],_)=>0,
                        (4,[v],false)=>{let n=if *v==1{i64::MIN}else if v&1!=0{-((*v>>1)as i64)}else{(*v>>1)as i64};if self.p.width<64{let bound=1i64<<(self.p.width-1);if n< -bound||n>=bound{return Err(Error::Unsupported);}(n as u64)&((1u64<<self.p.width)-1)}else{n as u64}},
                        (6,[v],true) if *v<=u32::MAX as u64&&f32::from_bits(*v as u32).is_finite()=>*v,
                        _=>return Err(Error::Unsupported)
                    };
                    self.p.constants[self.p.constant_count]=value;self.p.constant_count+=1;
                }else if r.block==12{
                    if !self.body||self.returned||self.const_active||r.blob.is_some(){return Err(Error::Shape);}
                    match (r.code,r.operands){
                        (1,[1]) if !self.blocks=>self.blocks=true,
                        (2,[a,b,op]) if self.blocks=>{
                            if self.p.count==OPS||1+self.p.args+self.p.constant_count+self.p.count>=VALUES{return Err(Error::Budget);}
                            let op=match op{0=>Op::Add,1=>Op::Sub,2=>Op::Mul,10=>Op::And,11=>Op::Or,12=>Op::Xor,_=>return Err(Error::Unsupported)};
                            if self.p.float&&!matches!(op,Op::Add|Op::Sub|Op::Mul){return Err(Error::Unsupported);}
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
    let kind=table.get(ret).ok_or(Error::Shape)?.kind;
    let (width,float)=match kind{Kind::Integer(w) if matches!(w,8|16|32|64)=>(w,false),Kind::Float(32)=>(32,true),_=>return Err(Error::Unsupported)};
    if args.is_empty()||args.len()>16||args.iter().any(|&a|a!=ret){return Err(Error::Unsupported);}
    let mut state=State::new(width,args.len());state.type_id=ret;state.p.float=float;let mut failure=None;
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
    #[test]fn resolves_local_constants_and_finite_float_operations(){
        let mut s=State::new(32,1);s.p.float=true;s.type_id=1;
        for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[1]),Event::Enter{block:11,parent:Some(12)},rec(11,1,&[1]),rec(11,6,&[1069547520]),rec(11,6,&[1073741824]),Event::Exit{block:11},rec(12,2,&[3,2,0]),rec(12,2,&[1,2,2]),rec(12,10,&[1]),Event::Exit{block:12}]{s.event(e).unwrap();}
        let p=s.finish().unwrap();assert_eq!(p.run(&[u64::from(2.0f32.to_bits())]),Ok(u64::from(7.0f32.to_bits())));assert_eq!(p.run(&[u64::from(f32::INFINITY.to_bits())]),Err(Error::Arguments));
    }
    #[test]fn refuses_unsafe_or_unknown_instruction_shapes(){
        for a in [&[2,1,0,1][..],&[2,1,3],&[2,1,7],&[0,1,0],&[3,1,0]]{
            assert!(start().event(rec(12,2,a)).is_err());
        }
        assert!(start().event(rec(12,11,&[])).is_err());
        assert!(start().event(rec(12,34,&[])).is_err());
        assert!(start().event(Event::Enter{block:11,parent:Some(8)}).is_err());
        let mut s=start();s.event(Event::Enter{block:11,parent:Some(12)}).unwrap();
        assert!(s.event(rec(11,4,&[2])).is_err());
        assert!(s.event(rec(11,1,&[1])).is_err());
        s.event(rec(11,1,&[0])).unwrap();
        assert!(s.event(rec(11,3,&[])).is_err());
        s.event(rec(11,4,&[7])).unwrap();s.event(Event::Exit{block:11}).unwrap();
        assert!(s.event(Event::Enter{block:11,parent:Some(12)}).is_err());
    }
}
