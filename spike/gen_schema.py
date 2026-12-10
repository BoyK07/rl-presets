"""Builds src/schema.json: the scalar properties each settings object can hold, as seen across the sample saves.

Used by the editor to list properties that are absent from a preset (game default) and to type new values.
"""
import glob, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rlsave

SUFFIXES = ["ProfileCameraSave_TA", "SoundSettingsSave_TA", "GameplaySettingsSave_TA", "ProfileGameplaySave_TA",
            "ProfileControlsSave_TA", "ProfileGamepadSave_TA", "ProfilePCSave_TA", "VideoSettingsSavePC_TA",
            "ProfileQuickChatSave_TA"]
KIND = {"BoolProperty": "bool", "IntProperty": "int", "QWordProperty": "qword", "FloatProperty": "float",
        "StrProperty": "str", "NameProperty": "name"}
seen = {}


def walk(suffix, props, path, structs):
    for p in props:
        name = p["name"] + ("[%d]" % p["index"] if p.get("index") else "")
        t = p["type"]
        if t == "StructProperty" and "value" in p:
            walk(suffix, p["value"], path + [name], structs + [p["struct"]])
            continue
        if t in KIND: kind, enum = KIND[t], None
        elif t == "ByteProperty":
            kind, enum = ("byte", None) if p["enum"] == "None" else ("enum", p["enum"])
        else:
            continue
        seen[(suffix, tuple(path + [name]), tuple(structs))] = (kind, enum)


files = glob.glob(os.path.join(os.path.dirname(__file__), "samples", "**", "*.save"), recursive=True)
for f in files:
    s = rlsave.Save.load(f)
    for o in s.objects:
        suf = o["type"].rsplit(".", 1)[-1]
        if suf in SUFFIXES:
            walk(suf, o["props"], [], [])
out = [{"obj": k[0], "path": list(k[1]), "structs": list(k[2]), "kind": v[0], **({"enum": v[1]} if v[1] else {})}
       for k, v in sorted(seen.items())]
dst = os.path.join(os.path.dirname(__file__), "..", "src", "schema.json")
with open(dst, "w") as fh:
    json.dump(out, fh, indent=0)
print(len(out), "entries from", len(files), "saves")
