"""Verify apply.py output: tabs == src, everything else == dst. Run: python -I verify_apply.py src dst out camera,audio"""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rlsave, apply, dump

src, dst, out = (rlsave.Save.load(p) for p in sys.argv[1:4])
tabs = sys.argv[4].split(",")
swapped = set()
for t in tabs:
    for suffix, scope in apply.TABS[t]:
        swapped.add((apply.locate(dst, suffix, scope), apply.locate(src, suffix, scope)))
ok = True
assert len(out.objects) == len(dst.objects) and out.root == dst.root and out.version == dst.version
di = {d: s for d, s in swapped}
for i, (o, d) in enumerate(zip(out.objects, dst.objects)):
    exp = src.objects[di[i]]["props"] if i in di else d["props"]
    if o["type"] != d["type"] or o["props"] != exp:
        ok = False; print("MISMATCH object", i, o["type"])
print("changed objects:", sorted(di), "| dump-level camera == src:",
      dump.dump_settings(out)["ProfileCameraSave_TA"][0]["props"] == dump.dump_settings(src)["ProfileCameraSave_TA"][0]["props"] if "camera" in tabs else "n/a")
raw = open(sys.argv[3], "rb").read()
print("out re-serializes bit-exact:", rlsave.Save.from_plain(rlsave.rlcrypto.decrypt_file(raw)).to_file_bytes() == raw)
print("VERIFY", "PASS" if ok else "FAIL")
