"""RL save envelope crypto: AES-256-ECB (Windows BCrypt via ctypes, no deps) + custom CRC32."""
import ctypes, struct
from ctypes import wintypes

KEY = bytes.fromhex("D78C324A9442943C6D65CE9881854C416899220CC7A14640939B963C932A6FAF")
CRC_SEED = 0xEFCBF201

_T = []
for _i in range(256):
    _c = _i << 24
    for _ in range(8):
        _c = ((_c << 1) ^ 0x04C11DB7) & 0xFFFFFFFF if _c & 0x80000000 else (_c << 1) & 0xFFFFFFFF
    _T.append(_c)

def crc32(data, seed=CRC_SEED):
    r = (~seed) & 0xFFFFFFFF
    for x in data:
        r = ((r << 8) & 0xFFFFFFFF) ^ _T[((r >> 24) ^ x) & 0xFF]
    return (~r) & 0xFFFFFFFF

_bc = ctypes.WinDLL("bcrypt")
_vp = ctypes.c_void_p

def _aes_ecb(data, decrypt):
    assert len(data) % 16 == 0
    h, hk = _vp(), _vp()
    assert _bc.BCryptOpenAlgorithmProvider(ctypes.byref(h), "AES", None, 0) == 0
    mode = "ChainingModeECB"
    mb = ctypes.create_unicode_buffer(mode)
    assert _bc.BCryptSetProperty(h, "ChainingMode", mb, (len(mode) + 1) * 2, 0) == 0
    kb = ctypes.create_string_buffer(KEY, 32)
    assert _bc.BCryptGenerateSymmetricKey(h, ctypes.byref(hk), None, 0, kb, 32, 0) == 0
    inb = ctypes.create_string_buffer(bytes(data), len(data))
    out = ctypes.create_string_buffer(len(data))
    n = wintypes.ULONG(0)
    fn = _bc.BCryptDecrypt if decrypt else _bc.BCryptEncrypt
    st = fn(hk, inb, len(data), None, None, 0, out, len(data), ctypes.byref(n), 0)
    assert st == 0 and n.value == len(data), hex(st & 0xFFFFFFFF)
    _bc.BCryptDestroyKey(hk); _bc.BCryptCloseAlgorithmProvider(h, 0)
    return out.raw

def decrypt_file(raw):
    ln, crc = struct.unpack_from("<II", raw, 0)
    ct = raw[8:8 + ln]
    assert len(ct) == ln and 8 + ln == len(raw), "unexpected trailing bytes / length"
    assert crc32(ct) == crc, "CRC mismatch"
    return _aes_ecb(ct, True)

def encrypt_file(plain):
    ct = _aes_ecb(plain, False)
    return struct.pack("<II", len(ct), crc32(ct)) + ct
