//! Original deterministic hive snapshot. Not a Windows hive file format.
//! Restore only before granting handles to any task. No live handles are saved.
use super::*;
const MAGIC: &[u8;8] = b"SVREG001";
const HEADER: usize = 24;
pub const MAX_SNAPSHOT: usize = HEADER + KEYS*(2+NAME) + VALUES*(10+NAME+DATA);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotError { Buffer, Format, Owner, Checksum, Registry(Error) }
type SResult<T> = core::result::Result<T,SnapshotError>;
impl From<Error> for SnapshotError { fn from(e:Error)->Self { Self::Registry(e) } }

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
fn put(out:&mut [u8], at:&mut usize, bytes:&[u8]) {
    out[*at..*at+bytes.len()].copy_from_slice(bytes);
    *at += bytes.len();
}
struct Reader<'a>{ bytes:&'a [u8], at:usize }
impl<'a> Reader<'a>{
    fn take(&mut self,n:usize)->SResult<&'a [u8]>{
        let end=self.at.checked_add(n).ok_or(SnapshotError::Format)?;
        let data=self.bytes.get(self.at..end).ok_or(SnapshotError::Format)?;
        self.at=end;
        Ok(data)
    }
    fn u16(&mut self)->SResult<usize>{ Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()) as usize) }
    fn u32(&mut self)->SResult<u32>{ Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap())) }
}
fn units(bytes:&[u8], out:&mut [u16;NAME])->SResult<usize>{
    if bytes.len()>NAME || !bytes.is_ascii() {return Err(SnapshotError::Format);}
    for (i,&b) in bytes.iter().enumerate(){out[i]=u16::from(b);}
    Ok(bytes.len())
}
impl Hive{
    /// Exact serialized length; only keys and values, no opaque handles or padding.
    pub fn snapshot_size(&self)->usize{
        HEADER+self.keys.iter().flatten().map(|k|2+k.name.len).sum::<usize>()
            +self.values.iter().flatten().map(|v|10+v.name.len+v.len).sum::<usize>()
    }
    /// A short output buffer is untouched. Extra output bytes are untouched.
    pub fn encode_snapshot(&self,out:&mut [u8])->SResult<usize>{
        let size=self.snapshot_size();
        if out.len()<size {return Err(SnapshotError::Buffer);}
        let keys=self.keys.iter().flatten().count();
        let values=self.values.iter().flatten().count();
        let mut at=0;
        put(out,&mut at,MAGIC);
        put(out,&mut at,&self.owner.to_le_bytes());
        put(out,&mut at,&(keys as u16).to_le_bytes());
        put(out,&mut at,&(values as u16).to_le_bytes());
        put(out,&mut at,&((size-HEADER) as u32).to_le_bytes());
        put(out,&mut at,&[0;4]);
        // Key deletion compacts populated slots and remaps all value indices.
        for k in self.keys.iter().flatten(){
            put(out,&mut at,&(k.name.len as u16).to_le_bytes());
            put(out,&mut at,k.name.text());
        }
        for v in self.values.iter().flatten(){
            put(out,&mut at,&(v.key as u16).to_le_bytes());
            put(out,&mut at,&(v.name.len as u16).to_le_bytes());
            put(out,&mut at,&v.kind.to_le_bytes());
            put(out,&mut at,&(v.len as u16).to_le_bytes());
            put(out,&mut at,v.name.text());
            put(out,&mut at,&v.bytes[..v.len]);
        }
        let crc=crc32(&out[HEADER..size]);
        out[20..24].copy_from_slice(&crc.to_le_bytes());
        Ok(at)
    }
    /// Decode into a fresh hive. Reject wrong owners, corrupt/truncated data,
    /// duplicate entries, invalid names/types, missing parents and trailing bytes.
    /// CRC detects accidental corruption, not malicious modification. Trusted
    /// storage ownership/permissions must authenticate the snapshot source.
    pub fn decode_snapshot(owner:u32,bytes:&[u8])->SResult<Self>{
        if bytes.len()<HEADER || bytes.len()>MAX_SNAPSHOT{return Err(SnapshotError::Format);}
        let mut r=Reader{bytes,at:0};
        if r.take(8)?!=MAGIC{return Err(SnapshotError::Format);}
        if r.u32()?!=owner || owner==0{return Err(SnapshotError::Owner);}
        let keys=r.u16()?;
        let values=r.u16()?;
        let len=r.u32()? as usize;
        let crc=r.u32()?;
        if !(2..=KEYS).contains(&keys) || values>VALUES || len!=bytes.len()-HEADER{
            return Err(SnapshotError::Format);
        }
        if crc32(&bytes[HEADER..])!=crc{return Err(SnapshotError::Checksum);}
        let mut hive=Self::new(owner)?;
        let mut text=[0u16;NAME];
        for i in 0..keys{
            let n=r.u16()?;
            let raw=r.take(n)?;
            let n=units(raw,&mut text)?;
            let name=Name::EMPTY.path(&text[..n])?;
            if name.text()!=raw{return Err(SnapshotError::Format);}
            if i<2{
                if hive.keys[i].unwrap().name!=name{return Err(SnapshotError::Format);}
            }else{
                if hive.find_key(raw).is_some() || hive.find_key(name.parent()).is_none(){
                    return Err(SnapshotError::Format);
                }
                hive.keys[i]=Some(Key{name});
            }
        }
        let p=Principal{uid:owner,task:1};
        for _ in 0..values{
            let key=r.u16()?;
            let name_len=r.u16()?;
            let kind=r.u32()?;
            let data_len=r.u16()?;
            let raw=r.take(name_len)?;
            let n=units(raw,&mut text)?;
            let name=Name::value(&text[..n])?;
            if name.text()!=raw || key>=keys || data_len>DATA || hive.values.iter().flatten().any(|v|v.key==key && v.name==name){
                return Err(SnapshotError::Format);
            }
            let data=r.take(data_len)?;
            // Reuse ordinary typed-value validation without exposing a handle.
            hive.handles[0].open=Some(Handle{task:p.task,key,rights:ALL});
            let token=Self::token(0,hive.handles[0].generation);
            hive.set(p,token,&text[..n],kind,data)?;
            hive.handles[0].open=None;
        }
        if r.at!=bytes.len(){return Err(SnapshotError::Format);}
        Ok(hive)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn w(s:&str)->Vec<u16>{s.encode_utf16().collect()}
    const P:Principal=Principal{uid:1000,task:41};
    #[test]
    fn deterministic_roundtrip_preserves_values_not_handles(){
        let mut h=Hive::new(P.uid).unwrap();
        let (key,_)=h.open(P,HKCU,&w("Software\\SysVoid"),ALL,true).unwrap();
        h.set(P,key,&w("Count"),REG_DWORD,&42u32.to_le_bytes()).unwrap();
        let text:Vec<u8>="dark".encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        h.set(P,key,&[],REG_SZ,&text).unwrap();
        h.set(P,key,&w("Blob"),REG_BINARY,&[0,255,4]).unwrap();
        let mut out=vec![0xa5;MAX_SNAPSHOT];
        let mut short=vec![0xa5;h.snapshot_size()-1];
        assert_eq!(h.encode_snapshot(&mut short),Err(SnapshotError::Buffer));
        assert!(short.iter().all(|&b|b==0xa5));
        let n=h.encode_snapshot(&mut out).unwrap();
        assert_eq!(n,h.snapshot_size());
        assert!(out[n..].iter().all(|&b|b==0xa5));
        let mut restored=Hive::decode_snapshot(P.uid,&out[..n]).unwrap();
        assert!(restored.handles_empty());
        assert_eq!(restored.query(P,key,&w("Count"),None),Err(Error::InvalidHandle));
        let mut same=vec![0;n];
        restored.encode_snapshot(&mut same).unwrap();
        assert_eq!(same,&out[..n]);
        let (fresh,_)=restored.open(P,HKCU,&w("software\\sysvoid"),QUERY,false).unwrap();
        let mut bytes=[0;4];
        assert_eq!(restored.query(P,fresh,&w("count"),Some(&mut bytes)),Ok((REG_DWORD,4)));
        assert_eq!(bytes,42u32.to_le_bytes());
        assert_eq!(restored.query(P,fresh,&[],None),Ok((REG_SZ,text.len())));
        assert_eq!(restored.query(P,fresh,&w("blob"),None),Ok((REG_BINARY,3)));
        assert!(matches!(Hive::decode_snapshot(1001,&out[..n]),Err(SnapshotError::Owner)));
        for i in 0..n{assert!(Hive::decode_snapshot(P.uid,&out[..i]).is_err());}
        let mut changed=out[..n].to_vec();
        changed[n-1]^=1;
        assert!(matches!(Hive::decode_snapshot(P.uid,&changed),Err(SnapshotError::Checksum)));
        changed=out[..n].to_vec();
        changed.push(0);
        assert!(Hive::decode_snapshot(P.uid,&changed).is_err());
    }
    #[test]
    fn semantic_corruption_rejected_even_with_valid_crc(){
        let h=Hive::new(P.uid).unwrap();
        let mut bytes=vec![0;h.snapshot_size()];
        h.encode_snapshot(&mut bytes).unwrap();
        // Replace the built-in Software key with a different canonical name.
        let index=HEADER+2+2;
        bytes[index]=b'x';
        let crc=crc32(&bytes[HEADER..]);
        bytes[20..24].copy_from_slice(&crc.to_le_bytes());
        assert!(matches!(Hive::decode_snapshot(P.uid,&bytes),Err(SnapshotError::Format)));
    }
}
