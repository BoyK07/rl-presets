"""dump.py <save> [outdir]: write settings objects as readable JSON to out/<name>.json.

Lossy view (for humans): props -> {name: value}; fixed-array slots -> name[index]; enums -> "Enum::Value".
Objects of the same type are listed in file order with their object index.
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rlsave

SETTINGS = ["ProfileCameraSave_TA", "SoundSettingsSave_TA", "GameplaySettingsSave_TA", "ProfileControlsSave_TA",
            "ProfileGamepadSave_TA", "ProfilePCSave_TA", "VideoSettingsSavePC_TA", "ProfileQuickChatSave_TA",
            "ProfileLoadoutSave_TA"]


def friendly(props):
    out = {}
    for p in props:
        key = p["name"] + ("[%d]" % p["index"] if p.get("index") else "")
        t = p["type"]
        if t == "ByteProperty":
            v = p["value"] if p["enum"] == "None" else "%s::%s" % (p["enum"], p["value"])
        elif t == "StructProperty":
            v = friendly(p["value"]) if "value" in p else {"_raw": p["raw"]}
        elif t == "ArrayProperty":
            k = p["elem"]
            if k == "struct": v = [friendly(i) for i in p["items"]]
            elif k == "struct_class": v = [dict(_class=i["class"], **friendly(i["props"])) for i in p["items"]]
            elif k == "empty": v = []
            elif k == "raw": v = {"_raw": p["raw"]}
            else: v = p["items"]
        else:
            v = p["value"]
        out[key] = v
    return out


def profile_owner(save):
    """object index -> (profile slot, ProfileName) via Profile_TA.SaveObjects."""
    owner = {}
    slot = 0
    for o in save.objects:
        if o["type"].endswith(".Profile_TA"):
            pr = {p["name"]: p for p in o["props"]}
            name = pr.get("ProfileName", {}).get("value")
            for idx in pr.get("SaveObjects", {}).get("items", []):
                owner[idx] = (slot, name)
            slot += 1
    return owner


def dump_settings(save):
    res = {}
    owner = profile_owner(save)
    for i, o in enumerate(save.objects):
        short = o["type"].split(".")[-1]
        if short in SETTINGS:
            e = {"object_index": i, "props": friendly(o["props"])}
            if i in owner:
                e["profile_slot"], e["profile_name"] = owner[i]
            res.setdefault(short, []).append(e)
    return res


if __name__ == "__main__":
    src = sys.argv[1]
    outdir = sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "out")
    os.makedirs(outdir, exist_ok=True)
    s = rlsave.Save.load(src)
    for name, objs in dump_settings(s).items():
        path = os.path.join(outdir, name + ".json")
        with open(path, "w", encoding="utf-8") as f:
            json.dump(objs, f, indent=1, ensure_ascii=False)
        print("%-26s %d object(s), %d props -> %s" % (name, len(objs), len(objs[0]["props"]), path))
