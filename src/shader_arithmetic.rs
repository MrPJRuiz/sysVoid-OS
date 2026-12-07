//! Restricted, side-effect-free LLVM arithmetic evaluator.
//! This is not a shader runtime: exactly one bounded scalar or fixed-vector
//! function, no globals, calls, memory, attributes or flags.
use crate::{shader_bitstream::{self,Event},shader_types::{self,Kind}};
const VALUES:usize=256;
const OPS:usize=128;
const BLOCKS:usize=16;
const MAX_BLOCK_VISITS:usize=4096;
const MAX_EXECUTED_OPS:usize=65536;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Term{Missing,Return(usize),Jump(usize),Branch{condition:usize,yes:usize,no:usize}}
#[derive(Clone,Copy)]
struct Block{start:usize,end:usize,term:Term}
const EMPTY_BLOCK:Block=Block{start:0,end:0,term:Term::Missing};
pub const MAX_LANES:usize=4;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Stream(shader_bitstream::Error),Types(shader_types::Error),Unsupported,Shape,Reference,Budget,Arguments}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Op{Add,Sub,Mul,And,Or,Xor,Extract,Insert(usize),Shuffle([u8;MAX_LANES]),Compare(u8),Select(usize),Phi([u16;BLOCKS])}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Shape{pub width:u32,pub float:bool,pub lanes:usize}
impl Shape{fn signed(self,v:u64)->i64{let shift=64-self.width;((v<<shift)as i64)>>shift}fn scalar(self)->Self{Self{lanes:1,..self}}fn mask(self)->u64{if self.width==64{u64::MAX}else{(1u64<<self.width)-1}}fn valid(self,v:u64)->bool{v&!self.mask()==0&&(!self.float||f32::from_bits(v as u32).is_finite())}}
#[derive(Clone,Copy)]
struct Instruction{op:Op,left:usize,right:usize}
const EMPTY:Instruction=Instruction{op:Op::Add,left:0,right:0};
pub struct Program{width:u32,float:bool,lanes:usize,args:usize,constants:[[u64;MAX_LANES];VALUES],constant_count:usize,shapes:[Option<Shape>;VALUES],ops:[Instruction;OPS],count:usize,block_count:usize,blocks:[Block;BLOCKS]}
impl Program{
    pub fn width(&self)->u32{self.width}
    pub fn is_float(&self)->bool{self.float}
    pub fn lanes(&self)->usize{self.lanes}
    pub fn constants(&self)->usize{self.constant_count}
    pub fn arguments(&self)->usize{self.args}
    pub fn instructions(&self)->usize{self.count}
    pub fn basic_blocks(&self)->usize{self.block_count}
    fn return_shape(&self)->Shape{Shape{width:self.width,float:self.float,lanes:self.lanes}}
    fn shape(&self,id:usize)->Option<Shape>{
        self.shapes.get(id).copied().flatten().or_else(||(id>0&&id<=self.args).then(||self.return_shape()))
    }
    pub fn argument_shape(&self,arg:usize)->Option<Shape>{if arg<self.args{self.shape(arg+1)}else{None}}
    pub fn run(&self,args:&[u64])->Result<u64,Error>{
        if self.lanes!=1{return Err(Error::Arguments);}
        Ok(self.run_flat(args)?[0])
    }
    pub fn run_vector(&self,args:&[u64])->Result<[u64;MAX_LANES],Error>{
        if self.lanes<2{return Err(Error::Arguments);}
        self.run_flat(args)
    }
    fn run_flat(&self,args:&[u64])->Result<[u64;MAX_LANES],Error>{
        let mut values=[[0u64;MAX_LANES];VALUES];let mut offset=0;
        for arg in 0..self.args{
            let shape=self.argument_shape(arg).ok_or(Error::Shape)?;
            let end=offset+shape.lanes;let input=args.get(offset..end).ok_or(Error::Arguments)?;
            if input.iter().any(|&v|!shape.valid(v)){return Err(Error::Arguments);}
            values[1+arg][..shape.lanes].copy_from_slice(input);offset=end;
        }
        if offset!=args.len(){return Err(Error::Arguments);}
        let base=1+self.args+self.constant_count;
        for i in 0..self.constant_count{
            values[1+self.args+i]=self.constants[i];
        }
        let mut current=0;let mut previous=None;
        let mut fuel=MAX_EXECUTED_OPS;
        for _ in 0..MAX_BLOCK_VISITS{
            let block=*self.blocks.get(current).filter(|_|current<self.block_count).ok_or(Error::Shape)?;
            let cost=block.end-block.start+1;fuel=fuel.checked_sub(cost).ok_or(Error::Budget)?;
            // Snapshot incoming phi values before committing any phi output.
            let mut pending=[[0u64;MAX_LANES];OPS];let mut first=block.start;
            while first<block.end{
                let Op::Phi(incoming)=self.ops[first].op else{break;};
                let pred:usize=previous.ok_or(Error::Shape)?;
                let id=usize::from(incoming[pred]);if id==0{return Err(Error::Reference);}
                pending[first]=values[id];first+=1;
            }
            values[base+block.start..base+first].copy_from_slice(&pending[block.start..first]);
            for i in first..block.end{
            let inst=&self.ops[i];
            let shape=self.shape(base+i).ok_or(Error::Shape)?;
            let a=values[inst.left];let b=values[inst.right];let mut result=[0;MAX_LANES];
            match inst.op{
                Op::Phi(_)=>return Err(Error::Shape),
                Op::Extract=>{
                    let n=usize::try_from(b[0]).map_err(|_|Error::Arguments)?;
                    if n>=self.shape(inst.left).ok_or(Error::Shape)?.lanes{return Err(Error::Arguments);}
                    result[0]=a[n];
                },
                Op::Insert(index)=>{
                    let n=usize::try_from(values[index][0]).map_err(|_|Error::Arguments)?;
                    if n>=shape.lanes{return Err(Error::Arguments);}
                    result=a;result[n]=b[0];
                },
                Op::Compare(pred)=>{
                    let input=self.shape(inst.left).ok_or(Error::Shape)?;
                    for lane in 0..shape.lanes{
                        let x=a[lane];let y=b[lane];
                        let yes=if input.float{
                            let x=f32::from_bits(x as u32);let y=f32::from_bits(y as u32);
                            match pred{0|8=>false,1|9=>x==y,2|10=>x>y,3|11=>x>=y,4|12=>x<y,5|13=>x<=y,6|14=>x!=y,7|15=>true,_=>return Err(Error::Unsupported)}
                        }else{match pred{
                            32=>x==y,33=>x!=y,34=>x>y,35=>x>=y,36=>x<y,37=>x<=y,
                            38=>input.signed(x)>input.signed(y),39=>input.signed(x)>=input.signed(y),
                            40=>input.signed(x)<input.signed(y),41=>input.signed(x)<=input.signed(y),
                            _=>return Err(Error::Unsupported)
                        }};
                        result[lane]=u64::from(yes);
                    }
                },
                Op::Select(condition)=>{
                    let cond=self.shape(condition).ok_or(Error::Shape)?;
                    for lane in 0..shape.lanes{
                        let flag=values[condition][if cond.lanes==1{0}else{lane}];
                        result[lane]=match flag{0=>b[lane],1=>a[lane],_=>return Err(Error::Shape)};
                    }
                },
                Op::Shuffle(mask)=>{
                    let n=self.shape(inst.left).ok_or(Error::Shape)?.lanes;
                    for (lane,&index) in mask[..shape.lanes].iter().enumerate(){
                        let index=usize::from(index);
                        if index>=2*n{return Err(Error::Shape);}
                        result[lane]=if index<n{a[index]}else{b[index-n]};
                    }
                },
                op=>for lane in 0..shape.lanes{
                    let a=a[lane];let b=b[lane];
                    result[lane]=if shape.float{
                        let a=f32::from_bits(a as u32);let b=f32::from_bits(b as u32);
                        let v=match op{Op::Add=>a+b,Op::Sub=>a-b,Op::Mul=>a*b,_=>return Err(Error::Unsupported)};
                        if !v.is_finite(){return Err(Error::Unsupported);}u64::from(v.to_bits())
                    }else{(match op{Op::Add=>a.wrapping_add(b),Op::Sub=>a.wrapping_sub(b),Op::Mul=>a.wrapping_mul(b),Op::And=>a&b,Op::Or=>a|b,Op::Xor=>a^b,_=>return Err(Error::Unsupported)})&shape.mask()};
                }
            }
            values[base+i]=result;
            }
            previous=Some(current);
            current=match block.term{
                Term::Return(id)=>return Ok(values[id]),
                Term::Jump(to)=>to,
                Term::Branch{condition,yes,no}=>match values[condition][0]{0=>no,1=>yes,_=>return Err(Error::Shape)},
                Term::Missing=>return Err(Error::Shape)
            };
        }
        Err(Error::Budget)
    }
}
struct State{p:Program,version:Option<u64>,function:bool,body:bool,entered:bool,blocks:bool,returned:bool,type_id:u16,const_active:bool,const_typed:bool,const_seen:bool,types:[Option<Shape>;512],constant_shape:Option<Shape>,current:usize,owners:[usize;VALUES],reachable:[bool;BLOCKS],predecessors:[u16;BLOCKS],dominators:[u16;BLOCKS],phi_end:usize}
impl State{
    fn new(width:u32,args:usize)->Self{Self{p:Program{width,float:false,lanes:1,args,constants:[[0;MAX_LANES];VALUES],constant_count:0,shapes:[None;VALUES],ops:[EMPTY;OPS],count:0,block_count:0,blocks:[EMPTY_BLOCK;BLOCKS]},version:None,function:false,body:false,entered:false,blocks:false,returned:false,type_id:0,const_active:false,const_typed:false,const_seen:false,types:[None;512],constant_shape:None,current:0,owners:[0;VALUES],reachable:[false;BLOCKS],predecessors:[0;BLOCKS],dominators:[0;BLOCKS],phi_end:0}}
    fn emit(&mut self,inst:Instruction,shape:Shape)->Result<(),Error>{
        let next=1+self.p.args+self.p.constant_count+self.p.count;
        if self.p.count==OPS||next>=VALUES{return Err(Error::Budget);}
        self.owners[next]=self.current;self.p.shapes[next]=Some(shape);self.p.ops[self.p.count]=inst;self.p.count+=1;Ok(())
    }
    fn value(&self,delta:u64)->Result<usize,Error>{
        let next=1+self.p.args+self.p.constant_count+self.p.count;
        let id=next.checked_sub(usize::try_from(delta).map_err(|_|Error::Reference)?).ok_or(Error::Reference)?;
        if id==0||id>=next{return Err(Error::Reference);}
        Ok(id)
    }
    fn available(&self,id:usize,block:usize)->bool{
        id<1+self.p.args+self.p.constant_count||self.dominators[block]&(1u16<<self.owners[id])!=0
    }
    fn edge(&mut self,to:usize){self.predecessors[to]|=1u16<<self.current;}
    fn phi(&mut self,operands:&[u64])->Result<(),Error>{
        if self.current==0||self.p.count!=self.phi_end{return Err(Error::Shape);}
        let (&type_id,pairs)=operands.split_first().ok_or(Error::Shape)?;
        if pairs.is_empty()||pairs.len()%2!=0||pairs.len()>2*BLOCKS{return Err(Error::Shape);}
        let shape=self.types.get(usize::try_from(type_id).map_err(|_|Error::Reference)?).copied().flatten().ok_or(Error::Unsupported)?;
        let next=1+self.p.args+self.p.constant_count+self.p.count;
        let mut incoming=[0u16;BLOCKS];let mut seen=0u16;
        for pair in pairs.chunks_exact(2){
            let pred=usize::try_from(pair[1]).map_err(|_|Error::Reference)?;
            if pred>=self.p.block_count||seen&(1u16<<pred)!=0{return Err(Error::Reference);}
            let delta=usize::try_from(pair[0]>>1).map_err(|_|Error::Reference)?;
            let id=if pair[0]&1==0{next.checked_sub(delta)}else{next.checked_add(delta)}.filter(|&id|id>0&&id<VALUES).ok_or(Error::Reference)?;
            incoming[pred]=id as u16;seen|=1u16<<pred;
        }
        self.emit(Instruction{op:Op::Phi(incoming),left:0,right:0},shape)?;self.phi_end=self.p.count;Ok(())
    }
    fn target(&self,id:u64)->Result<usize,Error>{
        let to=usize::try_from(id).map_err(|_|Error::Reference)?;
        if to==0||to>=self.p.block_count{return Err(Error::Unsupported);}Ok(to)
    }
    fn terminate(&mut self,term:Term)->Result<(),Error>{
        if self.current>=self.p.block_count{return Err(Error::Shape);}
        self.p.blocks[self.current].end=self.p.count;self.p.blocks[self.current].term=term;
        match term{Term::Jump(to)=>self.edge(to),Term::Branch{yes,no,..}=>{if yes==no{return Err(Error::Unsupported);}self.edge(yes);self.edge(no);},_=>{}}
        self.current+=1;
        if self.current==self.p.block_count{self.returned=true;}else{
            self.p.blocks[self.current].start=self.p.count;self.phi_end=self.p.count;

        }
        Ok(())
    }
    fn event(&mut self,event:Event<'_>)->Result<(),Error>{
        match event{
            Event::Enter{block:12,parent:Some(8)} if self.function&&!self.entered=>{self.body=true;self.entered=true;},
            Event::Enter{block:12,..}=>return Err(Error::Shape),
            Event::Exit{block:12}=>{if !self.body||!self.returned{return Err(Error::Shape);}self.body=false;},
            Event::Enter{block:11,parent:Some(12)} if self.body&&self.blocks&&!self.returned&&self.current==0&&self.p.count==0&&!self.const_seen=>{self.const_active=true;self.const_seen=true;},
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
                    if let (1,[id])=(r.code,r.operands){
                        self.constant_shape=self.types.get(usize::try_from(*id).map_err(|_|Error::Reference)?).copied().flatten().or_else(||(*id==u64::from(self.type_id)).then(||self.p.return_shape()));
                        if self.constant_shape.is_none(){return Err(Error::Unsupported);}self.const_typed=true;return Ok(());
                    }
                    if !self.const_typed||1+self.p.args+self.p.constant_count>=VALUES{return Err(Error::Budget);}
                    let shape=self.constant_shape.ok_or(Error::Shape)?;
                    let mut value=[0;MAX_LANES];
                    match (r.code,r.operands,shape.float){
                        (2,[],_)=>{},
                        (4,[v],false) if shape.lanes==1=>{
                            let n=if *v==1{i64::MIN}else if v&1!=0{-((*v>>1)as i64)}else{(*v>>1)as i64};
                            if shape.width<64{let bound=1i64<<(shape.width-1);if n< -bound||n>=bound&&!(shape.width==1&&n==1){return Err(Error::Unsupported);}}
                            value[0]=(n as u64)&shape.mask();
                        },
                        (6,[v],true) if shape.lanes==1&&shape.valid(*v)=>value[0]=*v,
                        (22,items,false) if shape.lanes>1&&items.len()==shape.lanes=>{
                            if items.iter().any(|&v|!shape.valid(v)){return Err(Error::Unsupported);}
                            value[..shape.lanes].copy_from_slice(items);
                        },
                        (7,ids,_) if shape.lanes>1&&ids.len()==shape.lanes=>{
                            for (lane,&id) in ids.iter().enumerate(){
                                let id=usize::try_from(id).map_err(|_|Error::Reference)?;
                                let at=id.checked_sub(1+self.p.args).ok_or(Error::Reference)?;
                                if at>=self.p.constant_count||self.p.shape(id)!=Some(shape.scalar()){return Err(Error::Reference);}
                                value[lane]=self.p.constants[at][0];
                            }
                        },
                        _=>return Err(Error::Unsupported)
                    };
                    self.p.shapes[1+self.p.args+self.p.constant_count]=Some(shape);self.p.constants[self.p.constant_count]=value;self.p.constant_count+=1;
                }else if r.block==12{
                    if !self.body||self.returned||self.const_active||r.blob.is_some(){return Err(Error::Shape);}
                    match (r.code,r.operands){
                        (1,[n]) if !self.blocks=>{
                            if !(1..=BLOCKS as u64).contains(n){return Err(Error::Budget);}
                            self.blocks=true;self.p.block_count=*n as usize;self.reachable[0]=true;self.dominators[0]=1;
                        },
                        (16,operands) if self.blocks=>self.phi(operands)?,
                        (2,[a,b,op]) if self.blocks=>{
                            if self.p.count==OPS||1+self.p.args+self.p.constant_count+self.p.count>=VALUES{return Err(Error::Budget);}
                            let op=match op{0=>Op::Add,1=>Op::Sub,2=>Op::Mul,10=>Op::And,11=>Op::Or,12=>Op::Xor,_=>return Err(Error::Unsupported)};
                            let left=self.value(*a)?;let right=self.value(*b)?;
                            let shape=self.p.shape(left).ok_or(Error::Shape)?;
                            if self.p.shape(right)!=Some(shape)||shape.float&&!matches!(op,Op::Add|Op::Sub|Op::Mul){return Err(Error::Unsupported);}
                            self.emit(Instruction{op,left,right},shape)?;
                        },
                        (6,[a,b]) if self.blocks=>{
                            let left=self.value(*a)?;let right=self.value(*b)?;
                            let shape=self.p.shape(left).ok_or(Error::Shape)?;let index=self.p.shape(right).ok_or(Error::Shape)?;
                            if shape.lanes<2||index.float||index.lanes!=1{return Err(Error::Unsupported);}
                            self.emit(Instruction{op:Op::Extract,left,right},shape.scalar())?;
                        },
                        (7,[a,b,c]) if self.blocks=>{
                            let left=self.value(*a)?;let right=self.value(*b)?;let idx=self.value(*c)?;
                            let shape=self.p.shape(left).ok_or(Error::Shape)?;let index=self.p.shape(idx).ok_or(Error::Shape)?;
                            if shape.lanes<2||self.p.shape(right)!=Some(shape.scalar())||index.float||index.lanes!=1{return Err(Error::Unsupported);}
                            self.emit(Instruction{op:Op::Insert(idx),left,right},shape)?;
                        },
                        (28,[a,b,pred]) if self.blocks=>{
                            let left=self.value(*a)?;let right=self.value(*b)?;
                            let input=self.p.shape(left).ok_or(Error::Shape)?;
                            if self.p.shape(right)!=Some(input)||!(if input.float{*pred<=15}else{(32..=41).contains(pred)}){return Err(Error::Unsupported);}
                            self.emit(Instruction{op:Op::Compare(*pred as u8),left,right},Shape{width:1,float:false,lanes:input.lanes})?;
                        },
                        (29,[a,b,c]) if self.blocks=>{
                            let left=self.value(*a)?;let right=self.value(*b)?;let condition=self.value(*c)?;
                            let shape=self.p.shape(left).ok_or(Error::Shape)?;let cond=self.p.shape(condition).ok_or(Error::Shape)?;
                            if self.p.shape(right)!=Some(shape)||cond.float||cond.width!=1||cond.lanes!=1&&cond.lanes!=shape.lanes{return Err(Error::Unsupported);}
                            self.emit(Instruction{op:Op::Select(condition),left,right},shape)?;
                        },
                        (8,[a,b,c]) if self.blocks=>{
                            let left=self.value(*a)?;let right=self.value(*b)?;let mask=self.value(*c)?;
                            let input=self.p.shape(left).ok_or(Error::Shape)?;let index=self.p.shape(mask).ok_or(Error::Shape)?;
                            if input.lanes<2||self.p.shape(right)!=Some(input)||index.float||index.width!=32||index.lanes<2{return Err(Error::Unsupported);}
                            let at=mask.checked_sub(1+self.p.args).ok_or(Error::Reference)?;
                            if at>=self.p.constant_count{return Err(Error::Unsupported);}
                            let mut selectors=[0u8;MAX_LANES];
                            for (lane,&v) in self.p.constants[at][..index.lanes].iter().enumerate(){
                                if v>=2*input.lanes as u64{return Err(Error::Unsupported);}
                                selectors[lane]=v as u8;
                            }
                            self.emit(Instruction{op:Op::Shuffle(selectors),left,right},Shape{lanes:index.lanes,..input})?;
                        },
                        (11,[to]) if self.blocks=>{let to=self.target(*to)?;self.terminate(Term::Jump(to))?;},
                        (11,[yes,no,c]) if self.blocks=>{
                            let yes=self.target(*yes)?;let no=self.target(*no)?;let condition=self.value(*c)?;
                            if self.p.shape(condition)!=Some(Shape{width:1,float:false,lanes:1}){return Err(Error::Unsupported);}
                            self.terminate(Term::Branch{condition,yes,no})?;
                        },
                        (10,[a]) if self.blocks=>{
                            let id=self.value(*a)?;if self.p.shape(id)!=Some(self.p.return_shape()){return Err(Error::Shape);}
                            self.terminate(Term::Return(id))?;
                        },
                        _=>return Err(Error::Unsupported)
                    }
                }
            }
        }Ok(())
    }
    fn finish(mut self)->Result<Program,Error>{
        if self.version.is_none()||!self.function||!self.entered||self.body||!self.returned||self.current!=self.p.block_count{return Err(Error::Shape);}
        self.validate_cfg()?;Ok(self.p)
    }
    fn validate_cfg(&mut self)->Result<(),Error>{
        let n=self.p.block_count;let all=((1u32<<n)-1)as u16;let base=1+self.p.args+self.p.constant_count;let end=base+self.p.count;
        let mut reachable=1u16;
        for _ in 0..n{for b in 1..n{if self.predecessors[b]&reachable!=0{reachable|=1u16<<b;}}}
        if reachable!=all||self.predecessors[0]!=0{return Err(Error::Shape);}
        self.dominators=[all;BLOCKS];self.dominators[0]=1;
        for _ in 0..n*n{
            let mut changed=false;
            for b in 1..n{let mut dom=all;for pred in 0..n{if self.predecessors[b]&(1u16<<pred)!=0{dom&=self.dominators[pred];}}
                dom|=1u16<<b;if self.dominators[b]!=dom{self.dominators[b]=dom;changed=true;}}
            if !changed{break;}
        }
        for b in 0..n{
            let block=self.p.blocks[b];
            for i in block.start..block.end{
                let inst=self.p.ops[i];let next=base+i;
                if let Op::Phi(incoming)=inst.op{
                    let mut seen=0u16;for (pred,&id) in incoming.iter().enumerate(){if id==0{continue;}let id=usize::from(id);seen|=1u16<<pred;
                        if id>=end||self.p.shape(id)!=self.p.shape(next)||!self.available(id,pred){return Err(Error::Reference);}}
                    if seen!=self.predecessors[b]{return Err(Error::Shape);}
                }else{
                    let check=|id:usize|id>0&&id<next&&self.available(id,b);
                    if !check(inst.left)||!check(inst.right){return Err(Error::Reference);}
                    if let Op::Insert(id)|Op::Select(id)=inst.op{if !check(id){return Err(Error::Reference);}}
                }
            }
            let check=|id:usize|id>0&&id<base+block.end&&self.available(id,b);
            match block.term{Term::Return(id)=>{if !check(id){return Err(Error::Reference);}},Term::Branch{condition,..}=>{if !check(condition){return Err(Error::Reference);}},Term::Jump(_)=>{},Term::Missing=>return Err(Error::Shape)}
        }
        Ok(())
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
    let shape_for=|id:u16|->Option<Shape>{
        let ty=table.get(id)?;
        let (kind,lanes)=match ty.kind{
            Kind::Vector{lanes,scalable:false} if (2..=MAX_LANES as u32).contains(&lanes)=>{
                let [element]=ty.references()else{return None;};(table.get(*element)?.kind,lanes as usize)
            },
            kind=>(kind,1)
        };
        let (width,float)=match kind{Kind::Integer(w) if matches!(w,1|8|16|32|64)=>(w,false),Kind::Float(32)=>(32,true),_=>return None};
        Some(Shape{width,float,lanes})
    };
    let result=shape_for(ret).ok_or(Error::Unsupported)?;
    if args.is_empty()||args.len()>16{return Err(Error::Unsupported);}
    let mut state=State::new(result.width,args.len());state.type_id=ret;state.p.float=result.float;state.p.lanes=result.lanes;
    for id in 0..table.types().len(){state.types[id]=shape_for(id as u16);}
    for (i,&arg) in args.iter().enumerate(){state.p.shapes[i+1]=Some(shape_for(arg).ok_or(Error::Unsupported)?);}
    let mut failure=None;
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
    #[test]fn vector_lanes_are_independent_and_checked_atomically(){
        let mut s=start();s.p.lanes=4;s.p.float=true;
        s.event(rec(12,2,&[2,1,0])).unwrap();s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();
        let p=s.finish().unwrap();
        let args=[1.0f32,2.0,3.0,4.0,10.0,20.0,30.0,40.0].map(|v|u64::from(v.to_bits()));
        let expected=[11.0f32,22.0,33.0,44.0].map(|v|u64::from(v.to_bits()));
        assert_eq!(p.run_vector(&args),Ok(expected));assert_eq!(p.run(&args[..2]),Err(Error::Arguments));
        assert_eq!(p.run_vector(&args[..7]),Err(Error::Arguments));
        let mut bad=args;bad[7]=u64::from(f32::INFINITY.to_bits());assert_eq!(p.run_vector(&bad),Err(Error::Arguments));
        let mut s=start();s.p.lanes=2;s.p.width=8;
        s.event(rec(12,2,&[2,1,0])).unwrap();s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();
        assert_eq!(s.finish().unwrap().run_vector(&[255,2,1,3]),Ok([0,5,0,0]));
    }
    #[test]fn typed_lane_operations_preserve_other_components_and_reject_invalid_indices(){
        let mut s=State::new(32,3);s.p.float=true;s.p.lanes=4;
        let vector=s.p.return_shape();let index=Shape{width:32,float:false,lanes:1};
        s.p.shapes[1]=Some(vector);s.p.shapes[2]=Some(vector.scalar());s.p.shapes[3]=Some(index);
        for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[1]),
            rec(12,7,&[3,2,1]),rec(12,10,&[1]),Event::Exit{block:12}]{s.event(e).unwrap();}
        let p=s.finish().unwrap();let mut input=[0u64;6];for (v,n) in input[..5].iter_mut().zip([1.0f32,2.0,3.0,4.0,9.0]){*v=u64::from(n.to_bits());}
        input[5]=1;assert_eq!(p.run_vector(&input),Ok([1.0f32,9.0,3.0,4.0].map(|n|u64::from(n.to_bits()))));
        input[5]=4;assert_eq!(p.run_vector(&input),Err(Error::Arguments));
        input[5]=u32::MAX as u64;assert_eq!(p.run_vector(&input),Err(Error::Arguments));
        let mut s=start();assert!(s.event(rec(12,6,&[2,1])).is_err());
        s.p.lanes=2;assert!(s.event(rec(12,6,&[2,1])).is_err());
    }
    #[test]fn shuffle_uses_only_constant_checked_selectors(){
        let mut s=start();s.p.lanes=2;s.p.float=true;
        s.types[1]=Some(Shape{width:32,float:false,lanes:4});
        s.event(Event::Enter{block:11,parent:Some(12)}).unwrap();
        s.event(rec(11,1,&[1])).unwrap();s.event(rec(11,22,&[1,2,0,3])).unwrap();s.event(Event::Exit{block:11}).unwrap();
        s.p.shapes[1]=Some(s.p.return_shape());s.p.shapes[2]=Some(s.p.return_shape());s.p.lanes=4;
        assert!(s.event(rec(12,8,&[3,2,1])).is_ok());
        s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();
        let p=s.finish().unwrap();
        let input=[1.0f32,2.0,10.0,20.0].map(|v|u64::from(v.to_bits()));
        assert_eq!(p.run_vector(&input),Ok([2.0f32,10.0,1.0,20.0].map(|v|u64::from(v.to_bits()))));
    }
    #[test]fn signed_unsigned_and_float_compare_select(){
        for (pred,expected) in [(38,2),(34,255)]{
            let mut s=start();s.p.width=8;
            s.event(rec(12,28,&[2,1,pred])).unwrap();
            s.event(rec(12,29,&[3,2,1])).unwrap();s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();
            assert_eq!(s.finish().unwrap().run(&[255,2]),Ok(expected));
        }
        let mut s=start();s.p.float=true;s.p.lanes=2;
        s.event(rec(12,28,&[2,1,4])).unwrap();s.event(rec(12,29,&[3,2,1])).unwrap();
        s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();
        assert_eq!(s.finish().unwrap().run_vector(&[1.0f32,4.0,3.0,2.0].map(|x|u64::from(x.to_bits()))),Ok([u64::from(1.0f32.to_bits()),u64::from(2.0f32.to_bits()),0,0]));
        assert!(start().event(rec(12,28,&[2,1,1])).is_err());
        assert!(start().event(rec(12,29,&[2,1,1])).is_err());
    }
    #[test]fn forward_branch_executes_only_chosen_block(){
        let mut s=State::new(32,2);
        s.p.shapes[1]=Some(Shape{width:1,float:false,lanes:1});
        for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[3]),
            rec(12,11,&[1,2,2]),rec(12,2,&[1,1,0]),rec(12,10,&[1]),rec(12,10,&[2]),Event::Exit{block:12}]{s.event(e).unwrap();}
        let p=s.finish().unwrap();assert_eq!(p.run(&[1,7]),Ok(14));assert_eq!(p.run(&[0,7]),Ok(7));
        let mut s=start();assert!(s.event(rec(12,11,&[0])).is_err());
    }
    #[test]fn rejects_cross_branch_value_and_unreachable_blocks(){
        let mut s=State::new(32,2);
        s.p.shapes[1]=Some(Shape{width:1,float:false,lanes:1});
        for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[3]),
            rec(12,11,&[1,2,2]),rec(12,2,&[1,1,0]),rec(12,10,&[1])]{s.event(e).unwrap();}
        s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();assert!(matches!(s.finish(),Err(Error::Reference)));
        let mut s=State::new(32,1);
        for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[3]),rec(12,11,&[2])]{s.event(e).unwrap();}
        s.event(rec(12,10,&[1])).unwrap();s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();assert!(matches!(s.finish(),Err(Error::Shape)));
    }
    fn diamond()->State{
        let mut s=State::new(32,3);s.p.shapes[1]=Some(Shape{width:1,float:false,lanes:1});
        s.types[0]=Some(Shape{width:32,float:false,lanes:1});
        for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[4]),
            rec(12,11,&[1,2,3]),rec(12,2,&[2,1,0]),rec(12,11,&[3]),rec(12,2,&[3,2,1]),rec(12,11,&[3])]{s.event(e).unwrap();}
        s
    }
    #[test]fn phi_selects_actual_predecessor_and_checks_exact_coverage(){
        let mut s=diamond();s.event(rec(12,16,&[0,4,1,2,2])).unwrap();
        s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();
        let p=s.finish().unwrap();assert_eq!(p.run(&[1,8,3]),Ok(11));assert_eq!(p.run(&[0,8,3]),Ok(5));
        for bad in [&[0,4,1][..],&[0,4,1,2,1],&[0,2,1,4,2],&[0,4,0,2,2],&[0,1,1,2,2]]{
            let mut s=diamond();if s.event(rec(12,16,bad)).is_ok(){s.event(rec(12,10,&[1])).unwrap();s.event(Event::Exit{block:12}).unwrap();assert!(s.finish().is_err());}
        }
        let mut s=diamond();s.event(rec(12,2,&[4,3,0])).unwrap();
        assert!(s.event(rec(12,16,&[0,6,1,4,2])).is_err());
    }
    #[test]fn loop_phi_carries_value_and_fuel_limits_nontermination(){
        let mut s=State::new(32,2);s.types[0]=Some(Shape{width:32,float:false,lanes:1});
        for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[3]),
            rec(12,11,&[1]),rec(12,16,&[0,4,0,3,1]),rec(12,2,&[1,2,0]),rec(12,28,&[1,4,36]),
            rec(12,11,&[1,2,1]),rec(12,10,&[2]),Event::Exit{block:12}]{s.event(e).unwrap();}
        let p=s.finish().unwrap();assert_eq!(p.run(&[5,2]),Ok(7));
        assert_eq!(p.run(&[5,0]),Ok(5));
        let mut s=State::new(32,1);for e in [rec(8,1,&[1]),rec(8,8,&[0,0,0]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[2]),rec(12,11,&[1]),rec(12,11,&[1]),Event::Exit{block:12}]{s.event(e).unwrap();}
        assert_eq!(s.finish().unwrap().run(&[1]),Err(Error::Budget));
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
