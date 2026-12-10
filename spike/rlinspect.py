import sys, struct, re, collections
enc, pt = sys.argv[1], sys.argv[2]
b = open(enc,'rb').read(); ln, crc = struct.unpack_from('<II', b, 0); ct = b[8:8+ln]
T=[]
for i in range(256):
    c=i<<24
    for _ in range(8): c=((c<<1)^0x04C11DB7)&0xFFFFFFFF if c&0x80000000 else (c<<1)&0xFFFFFFFF
    T.append(c)
def crc32(data, seed):
    r=(~seed)&0xFFFFFFFF
    for x in data: r=((r<<8)&0xFFFFFFFF)^T[((r>>24)^x)&0xFF]
    return (~r)&0xFFFFFFFF
print('crc stored %08X calc %08X' % (crc, crc32(ct,0xEFCBF201)))
p = open(pt,'rb').read()
names = re.findall(rb'[A-Za-z_][A-Za-z0-9_]{3,}\x00', p)
cnt = collections.Counter(n[:-1].decode() for n in names)
kw = re.compile(sys.argv[3], re.I)
print(sorted(k for k in cnt if kw.search(k))[:120])
