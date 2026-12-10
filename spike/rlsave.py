"""Rocket League .save codec: decrypt -> object tree -> serialize -> encrypt.

Plaintext = F005BA11 7FFFFFFF | engine,licensee,type (i32 x3) | savedata_len(u32, includes itself)
            | savedata blob | i32 nTypes | nTypes * (str type, u32 filepos, u32 index) | zero pad to 16.
Blob = FFFFFFFF + root property list, then per object (in table order) FFFFFFFF + property list.
filepos = (offset of the object's FFFFFFFF marker within the blob) + 4.
Property list = repeated (str name, str type, i32 size, i32 index, value) terminated by str "None".
"""
import struct, sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rlcrypto

MAGIC1, MAGIC2, OBJHDR = 0xF005BA11, 0x7FFFFFFF, 0xFFFFFFFF

# Array names whose 4-byte elements are floats (indistinguishable from ints by bytes alone).
FLOAT_ARRAYS = set()


class ParseError(Exception):
    pass


# ---------------------------------------------------------------- primitives
class R:
    def __init__(self, b, pos=0):
        self.b, self.pos = b, pos

    def take(self, n):
        if n < 0 or self.pos + n > len(self.b):
            raise ParseError("eof")
        v = self.b[self.pos:self.pos + n]
        self.pos += n
        return v

    def i32(self): return struct.unpack("<i", self.take(4))[0]
    def u32(self): return struct.unpack("<I", self.take(4))[0]
    def u64(self): return struct.unpack("<Q", self.take(8))[0]
    def f32(self): return struct.unpack("<f", self.take(4))[0]

    def str(self):
        start = self.pos
        n = self.i32()
        if n == 0:
            return None
        if n > 0:
            raw = self.take(n)
            if raw[-1] != 0:
                raise ParseError("str not nul-terminated")
            s = raw[:-1].decode("cp1252")
        else:
            raw = self.take(-n * 2)
            if raw[-2:] != b"\0\0":
                raise ParseError("wstr not nul-terminated")
            s = raw[:-2].decode("utf-16-le")
        if enc_str(s) != self.b[start:self.pos]:
            raise ParseError("string not canonically re-encodable")
        return s


def enc_str(s):
    if s is None:
        return struct.pack("<i", 0)
    if any(ord(c) > 255 for c in s):
        return struct.pack("<i", -(len(s) + 1)) + s.encode("utf-16-le") + b"\0\0"
    return struct.pack("<i", len(s) + 1) + s.encode("cp1252") + b"\0"


# ---------------------------------------------------------------- properties
# prop = {"name","type","index"?, ...}; "type" is the on-disk tag. Value fields:
#  BoolProperty/IntProperty/ObjectProperty/QWordProperty/FloatProperty/StrProperty/NameProperty: "value"
#  ByteProperty: "enum" ("None" => value is a raw byte, else value is an enum-name string)
#  StructProperty: "struct" (type name) + "value" (list of props) or "raw" (hex) if body is not a prop list
#  ArrayProperty: "elem" in int|float|byte|qword|str|struct|struct_class|empty|raw + "items" (or "raw","count")
# "size" is only stored when the on-disk size differs from the computed one.

def read_props(r, end=None):
    props = []
    while True:
        name = r.str()
        if name == "None":
            return props
        if name is None:
            raise ParseError("null prop name")
        props.append(read_prop(r, name))
        if end is not None and r.pos > end:
            raise ParseError("overrun")


def read_prop(r, name):
    typ = r.str()
    size = r.i32()
    index = r.i32()
    p = {"name": name, "type": typ}
    if index:
        p["index"] = index
    start = r.pos
    if typ == "BoolProperty":
        v = r.take(1)[0]
        p["value"] = bool(v) if v in (0, 1) else v
        start = r.pos  # bool size field is 0 although a byte follows
        size_adj = 0
    elif typ in ("IntProperty", "ObjectProperty"): p["value"] = r.i32()
    elif typ == "QWordProperty": p["value"] = r.u64()
    elif typ == "FloatProperty": p["value"] = r.f32()
    elif typ in ("StrProperty", "NameProperty"): p["value"] = r.str()
    elif typ == "ByteProperty":
        p["enum"] = r.str()
        start = r.pos  # size excludes the enum-name string
        p["value"] = r.take(1)[0] if p["enum"] == "None" else r.str()
    elif typ == "StructProperty":
        p["struct"] = r.str()
        start = r.pos  # size excludes the struct-name string
        try:
            sub = R(r.b, r.pos)
            body = read_props(sub, start + size)
            if sub.pos != start + size:
                raise ParseError("struct size")
            p["value"] = body
            r.pos = sub.pos
        except ParseError:
            r.pos = start
            p["raw"] = r.take(size).hex()
    elif typ == "ArrayProperty":
        read_array(r, p, size)
    else:
        raise ParseError("unknown prop type %r at %d" % (typ, r.pos))
    if r.pos - start != size:
        p["size"] = size
    return p


def read_array(r, p, size):
    start = r.pos
    n = r.i32()
    rest = size - 4
    body = r.b[r.pos:start + size]
    if n == 0:
        p["elem"] = "empty"
        r.pos = start + size
        if rest != 0:
            p["elem"] = "raw"; p["count"] = 0; p["raw"] = body.hex()
        return

    def try_struct_class():
        s = R(body); items = []
        for _ in range(n):
            tn = s.str()
            if s.u32() != OBJHDR: raise ParseError("hdr")
            items.append({"class": tn, "props": read_props(s)})
        return items, s

    def try_struct_plain():
        s = R(body)
        return [read_props(s) for _ in range(n)], s

    def try_str():
        s = R(body)
        return [s.str() for _ in range(n)], s

    cands = []
    if rest == 4 * n: cands.append(("float" if p["name"] in FLOAT_ARRAYS else "int", None))
    if rest == n: cands.append(("byte", None))
    if rest == 8 * n: cands.append(("qword", None))
    cands += [("struct_class", try_struct_class), ("struct", try_struct_plain), ("str", try_str)]
    for kind, fn in cands:
        try:
            if kind == "int": items = list(struct.unpack("<%di" % n, body))
            elif kind == "float": items = list(struct.unpack("<%df" % n, body))
            elif kind == "byte": items = list(body)
            elif kind == "qword": items = list(struct.unpack("<%dQ" % n, body))
            else:
                items, s = fn()
                if s.pos != len(body): raise ParseError("len")
            p["elem"] = kind
            p["items"] = items
            r.pos = start + size
            return
        except (ParseError, struct.error):
            continue
    p["elem"] = "raw"
    p["raw"] = body.hex()
    p["count"] = n
    r.pos = start + size


# ---------------------------------------------------------------- writer
def write_props(props):
    return b"".join(write_prop(p) for p in props) + enc_str("None")


def write_prop(p):
    typ = p["type"]
    head = enc_str(p["name"]) + enc_str(typ)
    index = struct.pack("<i", p.get("index", 0))
    pre = b""  # bytes between the tag and the body that are not counted in size
    if typ == "BoolProperty": body = bytes([int(p["value"])]); size = 0
    elif typ in ("IntProperty", "ObjectProperty"): body = struct.pack("<i", p["value"]); size = 4
    elif typ == "QWordProperty": body = struct.pack("<Q", p["value"]); size = 8
    elif typ == "FloatProperty": body = struct.pack("<f", p["value"]); size = 4
    elif typ in ("StrProperty", "NameProperty"): body = enc_str(p["value"]); size = len(body)
    elif typ == "ByteProperty":
        pre = enc_str(p["enum"])
        body = bytes([p["value"]]) if p["enum"] == "None" else enc_str(p["value"])
        size = len(body)
    elif typ == "StructProperty":
        pre = enc_str(p["struct"])
        body = bytes.fromhex(p["raw"]) if "raw" in p else write_props(p["value"])
        size = len(body)
    elif typ == "ArrayProperty":
        k = p["elem"]
        if k == "empty": items = b""
        elif k == "raw": items = bytes.fromhex(p["raw"])
        elif k == "int": items = struct.pack("<%di" % len(p["items"]), *p["items"])
        elif k == "float": items = struct.pack("<%df" % len(p["items"]), *p["items"])
        elif k == "byte": items = bytes(p["items"])
        elif k == "qword": items = struct.pack("<%dQ" % len(p["items"]), *p["items"])
        elif k == "str": items = b"".join(enc_str(s) for s in p["items"])
        elif k == "struct": items = b"".join(write_props(i) for i in p["items"])
        elif k == "struct_class":
            items = b"".join(enc_str(i["class"]) + struct.pack("<I", OBJHDR) + write_props(i["props"]) for i in p["items"])
        else: raise ValueError(k)
        n = p["count"] if k in ("raw",) else len(p.get("items", ()))
        body = struct.pack("<i", n) + items
        size = len(body)
    else:
        raise ValueError(typ)
    size = p.get("size", size)
    return head + struct.pack("<i", size) + index + pre + body


# ---------------------------------------------------------------- save file
class Save:
    def __init__(self):
        self.version = (868, 34, 0)
        self.root = []          # property list of the root object
        self.objects = []       # [{"type": str, "props": [...]}]

    @classmethod
    def from_plain(cls, p):
        s = cls()
        m1, m2 = struct.unpack_from("<II", p, 0)
        if (m1, m2) != (MAGIC1, MAGIC2):
            raise ParseError("bad magic")
        s.version = struct.unpack_from("<iii", p, 8)
        base = 20
        sl = struct.unpack_from("<I", p, base)[0]
        blob = p[base + 4:base + sl]
        r = R(p, base + sl)
        n = r.i32()
        table = [(r.str(), r.u32(), r.u32()) for _ in range(n)]
        if any(p[r.pos:]):
            raise ParseError("non-zero padding")
        br = R(blob)
        if br.u32() != OBJHDR: raise ParseError("root hdr")
        s.root = read_props(br)
        for i, (tn, fp, idx) in enumerate(table):
            if idx != i or fp - 4 != br.pos:
                raise ParseError("object %d expected at %d, table says %d" % (i, br.pos, fp - 4))
            if br.u32() != OBJHDR: raise ParseError("obj hdr")
            s.objects.append({"type": tn, "props": read_props(br)})
        if br.pos != len(blob):
            raise ParseError("trailing blob bytes %d" % (len(blob) - br.pos))
        return s

    @classmethod
    def load(cls, path):
        with open(path, "rb") as f:
            return cls.from_plain(rlcrypto.decrypt_file(f.read()))

    def to_plain(self):
        blob = struct.pack("<I", OBJHDR) + write_props(self.root)
        table = b""
        for i, o in enumerate(self.objects):
            fp = len(blob) + 4  # marker offset within blob, +4 for the savedata_len field
            blob += struct.pack("<I", OBJHDR) + write_props(o["props"])
            table += enc_str(o["type"]) + struct.pack("<II", fp, i)
        out = struct.pack("<II", MAGIC1, MAGIC2) + struct.pack("<iii", *self.version) \
            + struct.pack("<I", 4 + len(blob)) + blob + struct.pack("<I", len(self.objects)) + table
        return out + b"\0" * ((-len(out)) % 16)

    def to_file_bytes(self):
        return rlcrypto.encrypt_file(self.to_plain())

    def save(self, path):
        with open(path, "wb") as f:
            f.write(self.to_file_bytes())

    def find(self, type_suffix):
        return [o for o in self.objects if o["type"].endswith(type_suffix)]


def _first_diff(a, b):
    return next((i for i in range(min(len(a), len(b))) if a[i] != b[i]), min(len(a), len(b)))


if __name__ == "__main__":
    for f in sys.argv[1:]:
        with open(f, "rb") as fh:
            raw = fh.read()
        try:
            s = Save.load(f)
        except ParseError as e:
            print("PARSE FAIL", f, e); continue
        out = s.to_file_bytes()
        if out == raw:
            print("OK bit-exact", os.path.basename(f), len(raw), "objects", len(s.objects))
        else:
            pl, po = rlcrypto.decrypt_file(raw), s.to_plain()
            dp = _first_diff(pl, po)
            print("DIFF", f, "len", len(pl), len(po), "plain first diff @", dp)
            print("  orig", pl[max(0, dp - 24):dp + 24].hex()); print("  ours", po[max(0, dp - 24):dp + 24].hex())
