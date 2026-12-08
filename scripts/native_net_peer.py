"""Loopback-only deterministic Ethernet peer for the native QEMU NIC gate."""
import ipaddress
import socket
import struct
import threading

GUEST = bytes.fromhex("525400535601")
ROUTER = bytes.fromhex("525400535602")
SRC = ipaddress.IPv6Address("fe80::2").packed
DST = ipaddress.IPv6Address("ff02::1").packed
ALL_ROUTERS = ipaddress.IPv6Address("ff02::2").packed
GUEST_IP = ipaddress.IPv6Address("fe80::1").packed
ANSWER = ipaddress.IPv6Address("2001:db8:5356::2").packed
QUESTION = b"\x06jarvis\x07example\x00\x00\x1c\x00\x01"


def checksum(data):
    if len(data) % 2:
        data += b"\0"
    value = sum(struct.unpack("!%dH" % (len(data)//2), data))
    while value >> 16:
        value = (value & 65535) + (value >> 16)
    return (~value) & 65535


def pseudo(src, dst, payload, protocol=58):
    return src + dst + struct.pack("!I3xB", len(payload), protocol) + payload


def neighbor_reply(frame):
    # Independent oracle for a multicast NS from the fixture link-local address.
    if len(frame)<86 or frame[:14]!=bytes.fromhex("3333ff000002")+GUEST+b"\x86\xdd":
        return None
    h=frame[14:54]
    dst=ipaddress.IPv6Address("ff02::1:ff00:2").packed
    if h[0]>>4!=6 or h[4:8]!=bytes([0,32,58,255]) or h[8:24]!=GUEST_IP or h[24:40]!=dst:
        return None
    b=frame[54:86]
    if b[:2]!=bytes([135,0]) or b[4:8]!=bytes(4) or b[8:24]!=SRC or b[24:]!=bytes([1,1])+GUEST:
        return None
    if checksum(pseudo(GUEST_IP,dst,b))!=0:
        return None
    a=bytearray(bytes([136,0,0,0,0xe0,0,0,0])+SRC+bytes([2,1])+ROUTER)
    a[2:4]=struct.pack("!H",checksum(pseudo(SRC,GUEST_IP,a)))
    return GUEST+ROUTER+b"\x86\xdd"+struct.pack("!IHBB",0x60000000,len(a),58,255)+SRC+GUEST_IP+a


def dns_reply(frame):
    if len(frame)<62 or frame[:14]!=ROUTER+GUEST+b"\x86\xdd":
        return None
    header=frame[14:54]
    if header[0]>>4!=6 or header[6]!=17 or header[8:24]!=GUEST_IP or header[24:40]!=SRC:
        return None
    n=int.from_bytes(header[4:6],"big")
    if n<8 or len(frame)<54+n:
        return None
    udp=frame[54:54+n]
    sport,dport,length,check=struct.unpack("!HHHH",udp[:8])
    if (sport,dport,length)!=(53056,53,n) or check==0 or checksum(pseudo(GUEST_IP,SRC,udp,17))!=0:
        return None
    if udp[8:]!=bytes.fromhex("535601000001000000000000")+QUESTION:
        return None
    dns=bytes.fromhex("535681800001000100000000")+QUESTION+bytes.fromhex("c00c001c00010000003c0010")+ANSWER
    body=bytearray(struct.pack("!HHHH",53,sport,8+len(dns),0)+dns)
    body[6:8]=struct.pack("!H",checksum(pseudo(SRC,GUEST_IP,body,17)) or 65535)
    ip=struct.pack("!IHBB",0x60000000,len(body),17,64)+SRC+GUEST_IP
    return GUEST+ROUTER+b"\x86\xdd"+ip+body


def tcp_segment(frame):
    if len(frame)<74 or frame[:14]!=ROUTER+GUEST+b"\x86\xdd":
        return None
    h=frame[14:54]
    if h[0]>>4!=6 or h[6]!=6 or h[8:24]!=GUEST_IP or h[24:40]!=SRC:
        return None
    n=int.from_bytes(h[4:6],"big")
    if not 20<=n<=128 or len(frame)<54+n:
        return None
    b=frame[54:54+n]
    if b[12]!=0x50 or checksum(pseudo(GUEST_IP,SRC,b,6))!=0:
        return None
    sport,dport,seq,ack,offset,flags,window,check,urgent=struct.unpack("!HHIIBBHHH",b[:20])
    if (sport,dport,urgent)!=(53057,443,0):
        return None
    return seq,ack,flags,bytes(b[20:])


def tcp_reply(seq,ack,flags,data=b""):
    b=bytearray(struct.pack("!HHIIBBHHH",443,53057,seq,ack,0x50,flags,4096,0,0)+data)
    b[16:18]=struct.pack("!H",checksum(pseudo(SRC,GUEST_IP,b,6)))
    h=struct.pack("!IHBB",0x60000000,len(b),6,64)+SRC+GUEST_IP
    return GUEST+ROUTER+b"\x86\xdd"+h+b


def reply(frame):
    if len(frame) < 62 or frame[:14] != bytes.fromhex("333300000002") + GUEST + b"\x86\xdd":
        return None
    header = frame[14:54]
    if header[0] >> 4 != 6 or header[6:8] != bytes([58,255]):
        return None
    n = int.from_bytes(header[4:6], "big")
    if n != 8 or len(frame) < 54+n or header[8:24] != bytes(16) or header[24:40] != ALL_ROUTERS:
        return None
    data = frame[54:54+n]
    if data[:2] != bytes([133,0]) or checksum(pseudo(bytes(16), ALL_ROUTERS, data)) != 0:
        return None
    # Test-only RA, documentation prefix, source link-layer and /64 PIO.
    body = bytearray(struct.pack("!BBHBBHII",134,0,0,64,0,1800,0,0))
    body += bytes([1,1]) + ROUTER
    body += struct.pack("!BBBBIII",3,4,64,0xc0,7200,3600,0)
    body += ipaddress.IPv6Address("2001:db8:5356::").packed
    body[2:4] = struct.pack("!H", checksum(pseudo(SRC,DST,body)))
    ip = struct.pack("!IHBB",0x60000000,len(body),58,255) + SRC + DST
    return bytes.fromhex("333300000001") + ROUTER + b"\x86\xdd" + ip + body


def dhcp_reply(frame, expected_kind):
    if len(frame)<342 or frame[:14]!=b"\xff"*6+GUEST+b"\x08\x00":
        return None
    h=frame[14:34]
    if h[0]!=0x45 or h[9]!=17 or h[12:20]!=b"\x00"*4+b"\xff"*4 or checksum(h)!=0:
        return None
    n=int.from_bytes(h[2:4],"big")
    if n!=328 or len(frame)<14+n:
        return None
    udp=frame[34:14+n]
    sport,dport,size,check=struct.unpack("!HHHH",udp[:8])
    if (sport,dport,size)!=(68,67,len(udp)) or not check or checksum(h[12:20]+struct.pack("!BBH",0,17,size)+udp)!=0:
        return None
    b=udp[8:]
    if b[:4]!=bytes([1,1,6,0]) or b[4:8]!=bytes.fromhex("53560042") or b[10:12]!=bytes([128,0]) or b[28:34]!=GUEST or b[236:240]!=bytes([99,130,83,99]):
        return None
    opts={};i=240
    while i<len(b):
        k=b[i];i+=1
        if k==0:continue
        if k==255:break
        if i>=len(b):return None
        size=b[i];i+=1
        if i+size>len(b) or k in opts:return None
        opts[k]=b[i:i+size];i+=size
    else:return None
    server=bytes([192,0,2,1]);address=bytes([192,0,2,20])
    if opts.get(53)!=bytes([expected_kind]) or opts.get(61)!=b"\x01"+GUEST:return None
    if expected_kind==3 and (opts.get(50)!=address or opts.get(54)!=server):return None
    if expected_kind==1 and (50 in opts or 54 in opts):return None
    payload=bytearray(300);payload[:4]=bytes([2,1,6,0]);payload[4:8]=b[4:8];payload[16:20]=address;payload[28:34]=GUEST;payload[236:240]=b[236:240]
    o=bytes([53,1,2 if expected_kind==1 else 5,54,4])+server+bytes([1,4,255,255,255,0,3,4])+server+bytes([6,4,192,0,2,53,51,4,0,0,14,16,255])
    payload[240:240+len(o)]=o
    dest=b"\xff"*4
    u=bytearray(struct.pack("!HHHH",67,68,308,0)+payload)
    u[6:8]=struct.pack("!H",checksum(server+dest+struct.pack("!BBH",0,17,len(u))+u) or 65535)
    ip=bytearray(struct.pack("!BBHHHBBH",0x45,0,328,0,0x4000,64,17,0)+server+dest)
    ip[10:12]=struct.pack("!H",checksum(ip))
    return b"\xff"*6+ROUTER+b"\x08\x00"+ip+u


class Peer:
    def __init__(self, ipv4_only=False):
        self.ipv4_only=ipv4_only

    def __enter__(self):
        self.listener = socket.socket()
        self.listener.bind(("127.0.0.1",0))
        self.listener.listen(1)
        self.listener.settimeout(0.2)
        self.stop = threading.Event()
        self.exchanged = threading.Event()
        self.rs_seen = threading.Event()
        self.dhcp_offer = threading.Event()
        self.dhcp_ack = threading.Event()
        self.dns_exchanged = threading.Event()
        self.neighbor_exchanged = threading.Event()
        self.tcp_exchanged = threading.Event()
        self.syn_seen = False
        self.payload_seen = False
        self.payload_exchanged = threading.Event()
        self.port = self.listener.getsockname()[1]
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()
        return self

    def __exit__(self, *_):
        self.stop.set()
        self.listener.close()
        self.thread.join(timeout=2)

    def serve(self):
        try:
            while not self.stop.is_set():
                try:
                    conn,_ = self.listener.accept()
                    break
                except TimeoutError:
                    continue
            else:
                return
            with conn:
                conn.settimeout(0.2)
                buf = bytearray()
                while not self.stop.is_set():
                    try:
                        chunk = conn.recv(8192)
                    except TimeoutError:
                        continue
                    if not chunk:
                        return
                    buf.extend(chunk)
                    while len(buf) >= 4:
                        length = int.from_bytes(buf[:4],"big")
                        if not 14 <= length <= 2048:
                            return
                        if len(buf) < 4+length:
                            break
                        frame = bytes(buf[4:4+length])
                        del buf[:4+length]
                        answer = reply(frame)
                        if self.ipv4_only:
                            if answer is not None:
                                self.rs_seen.set()
                                continue # Simulate an IPv4-only LAN.
                            if not self.rs_seen.is_set():
                                continue
                            kind=3 if self.dhcp_offer.is_set() else 1
                            answer=dhcp_reply(frame,kind)
                            if answer:
                                conn.sendall(struct.pack("!I",len(answer))+answer)
                                (self.dhcp_ack if kind==3 else self.dhcp_offer).set()
                            continue
                        event = self.exchanged
                        if answer is None:
                            answer = neighbor_reply(frame)
                            event = self.neighbor_exchanged
                        if answer is None and self.neighbor_exchanged.is_set():
                            answer = dns_reply(frame)
                            event = self.dns_exchanged
                        if answer is None:
                            segment=tcp_segment(frame)
                            if segment==(0x53560001,0,2,b"") and self.dns_exchanged.is_set():
                                answer=tcp_reply(0x53560002,0x53560002,0x12)
                                self.syn_seen=True
                                conn.sendall(struct.pack("!I",len(answer))+answer)
                                continue
                            if self.syn_seen and segment==(0x53560002,0x53560003,16,b""):
                                self.tcp_exchanged.set()
                                continue
                            if self.tcp_exchanged.is_set() and segment==(0x53560002,0x53560003,24,b"SYSVOID-PING"):
                                answer=tcp_reply(0x53560003,0x53560002+len(b"SYSVOID-PING"),24,b"SYSVOID-PONG")
                                self.payload_seen=True
                                conn.sendall(struct.pack("!I",len(answer))+answer)
                                continue
                            if self.payload_seen and segment==(0x53560002+len(b"SYSVOID-PING"),0x53560003+len(b"SYSVOID-PONG"),16,b""):
                                self.payload_exchanged.set()
                                continue
                        if answer:
                            conn.sendall(struct.pack("!I",len(answer))+answer)
                            event.set()
        except OSError:
            return


if __name__ == "__main__":
    body = bytearray([133,0,0,0,0,0,0,0])
    body[2:4] = struct.pack("!H",checksum(pseudo(bytes(16),ALL_ROUTERS,body)))
    frame = bytes.fromhex("333300000002")+GUEST+b"\x86\xdd"+struct.pack("!IHBB",0x60000000,8,58,255)+bytes(16)+ALL_ROUTERS+body
    ans = reply(frame)
    assert ans and checksum(pseudo(SRC,DST,ans[54:])) == 0
    assert reply(frame[:-1]) is None
    assert reply(frame[:-1]+bytes([1])) is None
    q=bytes.fromhex("535601000001000000000000")+QUESTION
    u=bytearray(struct.pack("!HHHH",53056,53,8+len(q),0)+q)
    u[6:8]=struct.pack("!H",checksum(pseudo(GUEST_IP,SRC,u,17)) or 65535)
    frame=ROUTER+GUEST+b"\x86\xdd"+struct.pack("!IHBB",0x60000000,len(u),17,64)+GUEST_IP+SRC+u
    a=dns_reply(frame)
    assert a and checksum(pseudo(SRC,GUEST_IP,a[54:],17))==0 and a.endswith(ANSWER)
    assert dns_reply(frame[:-1]) is None
    print("PASS: deterministic IPv6 peer validates RS and DNS queries and returns checksummed responses")
