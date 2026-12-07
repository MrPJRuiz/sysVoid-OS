//! Private software stage adapter for the restricted pure LLVM evaluator.
//! Inputs and outputs are explicit float4 registers, not DXIL signatures.
//! No public D3D12 shader acceptance, semantics, resources or GPU execution.
use crate::shader_arithmetic::{self,Program,Shape};
const FLOAT4:Shape=Shape{width:32,float:true,lanes:4};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Stage{Vertex,Pixel}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Program(shader_arithmetic::Error),Signature,Stage,Inputs}
pub struct StageProgram{program:Program,stage:Stage}
impl StageProgram{
    pub fn compile(bytes:&[u8],stage:Stage)->Result<Self,Error>{
        let program=shader_arithmetic::compile(bytes).map_err(Error::Program)?;
        if program.width()!=32||!program.is_float()||program.lanes()!=4||
            !(1..=2).contains(&program.arguments())||
            (0..program.arguments()).any(|i|program.argument_shape(i)!=Some(FLOAT4)){
            return Err(Error::Signature);
        }
        Ok(Self{program,stage})
    }
    pub fn stage(&self)->Stage{self.stage}
    pub fn inputs(&self)->usize{self.program.arguments()}
    /// Limit aggregate raster work: one straight-line block, at most 32 operations.
    pub fn raster_eligible(&self)->bool{self.program.basic_blocks()==1&&self.program.instructions()<=32}
    /// No output is committed unless every argument and operation succeeds.
    pub fn execute(&self,registers:&[[f32;4]])->Result<[f32;4],Error>{
        if registers.len()!=self.inputs(){return Err(Error::Inputs);}
        let mut bits=[0u64;8];
        for (i,register) in registers.iter().enumerate(){
            for (lane,&v) in register.iter().enumerate(){
                if !v.is_finite(){return Err(Error::Inputs);}
                bits[i*4+lane]=u64::from(v.to_bits());
            }
        }
        let result=self.program.run_vector(&bits[..registers.len()*4]).map_err(Error::Program)?;
        Ok(result.map(|v|f32::from_bits(v as u32)))
    }
    pub fn vertex_position(&self,registers:&[[f32;4]])->Result<[f32;4],Error>{
        if self.stage!=Stage::Vertex{return Err(Error::Stage);}
        self.execute(registers)
    }
    /// Private adapter conversion to RGBA8 UNORM. Clamping and round-to-nearest
    /// are explicit; this is not a complete D3D12 render target conversion.
    pub fn pixel_rgba8(&self,registers:&[[f32;4]])->Result<[u8;4],Error>{
        if self.stage!=Stage::Pixel{return Err(Error::Stage);}
        Ok(self.execute(registers)?.map(|v|(v.clamp(0.0,1.0)*255.0+0.5)as u8))
    }
}
// Original minimal LLVM bitstream fixture: float4 add(float4,float4).
// Encoded independently from the public LLVM bitcode record definitions.
pub(crate) const FIXTURE:&[u8]=&[66,67,192,222,33,12,0,0,14,0,0,0,11,130,32,17,3,0,0,0,4,0,0,0,11,130,97,3,48,70,32,128,85,4,16,4,1,0,0,0,67,6,1,0,194,48,0,0,3,0,0,0,11,130,96,194,32,4,192,148,32,0,0,0,0,0,0,0];
pub fn qualification()->bool{
    let Ok(vertex)=StageProgram::compile(FIXTURE,Stage::Vertex)else{return false;};
    let Ok(pixel)=StageProgram::compile(FIXTURE,Stage::Pixel)else{return false;};
    let registers=[[0.25,0.5,-0.5,0.5],[0.25,0.5,0.25,0.5]];
    if vertex.vertex_position(&registers)!=Ok([0.5,1.0,-0.25,1.0])||
        pixel.pixel_rgba8(&registers)!=Ok([128,255,0,255])||
        pixel.vertex_position(&registers)!=Err(Error::Stage)||
        vertex.pixel_rgba8(&registers)!=Err(Error::Stage)||
        pixel.pixel_rgba8(&registers[..1])!=Err(Error::Inputs){return false;}
    let mut bad=registers;bad[1][3]=f32::INFINITY;
    pixel.pixel_rgba8(&bad)==Err(Error::Inputs)&&
        StageProgram::compile(&FIXTURE[..FIXTURE.len()-1],Stage::Pixel).is_err()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn private_stage_native_probe(){assert!(qualification());}
    #[test]fn refuses_nonfinite_result_and_keeps_inputs_unchanged(){
        let p=StageProgram::compile(FIXTURE,Stage::Pixel).unwrap();
        let input=[[f32::MAX,0.0,0.0,1.0],[f32::MAX,0.0,0.0,0.0]];
        let before=input;assert_eq!(p.pixel_rgba8(&input),Err(Error::Program(shader_arithmetic::Error::Unsupported)));
        assert_eq!(input,before);
    }
}
