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


def checksum(data):
    if len(data) % 2:
        data += b"\0"
    value = sum(struct.unpack("!%dH" % (len(data)//2), data))
    while value >> 16:
        value = (value & 65535) + (value >> 16)
    return (~value) & 65535


def pseudo(src, dst, payload):
    return src + dst + struct.pack("!I3xB", len(payload), 58) + payload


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


class Peer:
    def __enter__(self):
        self.listener = socket.socket()
        self.listener.bind(("127.0.0.1",0))
        self.listener.listen(1)
        self.listener.settimeout(0.2)
        self.stop = threading.Event()
        self.exchanged = threading.Event()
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
                        if answer:
                            conn.sendall(struct.pack("!I",len(answer))+answer)
                            self.exchanged.set()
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
    print("PASS: deterministic IPv6 peer validates RS and constructs checksummed RA")
