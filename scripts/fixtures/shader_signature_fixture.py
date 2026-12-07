"""Generate original structural SM6 signature containers; not executable shaders."""
import struct
import sys
from pathlib import Path

def signature(rows):
    data = bytearray(struct.pack("<II", len(rows), 8))
    names = bytearray()
    for name, system, register in rows:
        offset = 8 + 32 * len(rows) + len(names)
        data += struct.pack("<IIIIII BB HI", 0, offset, 0, system, 3, register, 15, 0, 0, 0)
        names += name.encode("ascii") + b"\0"
    data += names
    data += bytes((-len(data)) % 4)
    return data

def container(stage, inputs, outputs):
    program = struct.pack("<II4sIII4s", stage << 16 | 0x60, 7, b"DXIL", 0x100, 16, 4, b"BC\xc0\xde")
    parts = [(b"DXIL", program), (b"ISG1", signature(inputs)), (b"OSG1", signature(outputs))]
    offset = 32 + 4 * len(parts)
    body = bytearray()
    offsets = []
    for tag, payload in parts:
        offsets.append(offset + len(body))
        body += tag + struct.pack("<I", len(payload)) + payload
    return b"DXBC" + bytes(16) + struct.pack("<III", 1, offset + len(body), len(parts)) + struct.pack("<III", *offsets) + body

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
vs = container(1, [("POSITION", 0, 0)], [("SV_Position", 1, 0)])
ps = container(0, [("SV_Position", 1, 0)], [("SV_Target", 64, 0)])
(out / "signature-vs.dxil").write_bytes(vs)
(out / "signature-ps.dxil").write_bytes(ps)
bad = bytearray(vs)
input_at = struct.unpack_from("<I", bad, 36)[0] + 8
struct.pack_into("<I", bad, input_at + 12, 8)
(out / "signature-bad.dxil").write_bytes(bad)
