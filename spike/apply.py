"""apply.py <src.save> <dst.save> <out.save> --tabs camera,audio

Copies whole settings objects from src into dst (dst object graph untouched) and writes a valid save to out.
Never point out at the live Rocket League folder while the game runs.
"""
import argparse, copy, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rlsave

# tab -> (object type suffix, scope). "profile" objects are found via the primary profile's SaveObjects list.
TABS = {
    "camera":   [("ProfileCameraSave_TA", "profile")],
    "audio":    [("SoundSettingsSave_TA", "global")],
    "gameplay": [("GameplaySettingsSave_TA", "global"), ("ProfileGameplaySave_TA", "profile")],
    "controls": [("ProfileControlsSave_TA", "profile"), ("ProfileGamepadSave_TA", "profile"), ("ProfilePCSave_TA", "profile")],
    "video":    [("VideoSettingsSavePC_TA", "global")],
    "chat":     [("ProfileQuickChatSave_TA", "profile")],
    # loadout intentionally absent: ProfileLoadoutSave_TA holds object-index references (LoadoutSets) into the save's own graph.
}


def locate(save, suffix, scope, profile_slot=0):
    """Return the index of the object to read/replace."""
    if scope == "global":
        hits = [i for i, o in enumerate(save.objects) if o["type"].endswith("." + suffix)]
    else:
        profs = [o for o in save.objects if o["type"].endswith(".Profile_TA")]
        sub = next(p["items"] for p in profs[profile_slot]["props"] if p["name"] == "SaveObjects")
        hits = [i for i in sub if save.objects[i]["type"].endswith("." + suffix)]
    if len(hits) != 1:
        raise SystemExit("expected exactly 1 %s (%s) in save, found %d" % (suffix, scope, len(hits)))
    return hits[0]


def has_object_refs(props):
    for p in props:
        if p["type"] == "ObjectProperty": return True
        if p["type"] == "StructProperty" and "value" in p and has_object_refs(p["value"]): return True
        if p.get("elem") == "struct" and any(has_object_refs(i) for i in p["items"]): return True
    return False


def apply_tabs(src, dst, tabs):
    changed = []
    for tab in tabs:
        for suffix, scope in TABS[tab]:
            si, di = locate(src, suffix, scope), locate(dst, suffix, scope)
            if has_object_refs(src.objects[si]["props"]):
                raise SystemExit("%s contains object references; cannot copy between saves" % suffix)
            assert src.objects[si]["type"] == dst.objects[di]["type"]
            dst.objects[di]["props"] = copy.deepcopy(src.objects[si]["props"])
            changed.append((tab, suffix, si, di))
    return changed


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("src"); ap.add_argument("dst"); ap.add_argument("out")
    ap.add_argument("--tabs", required=True, help="comma list of: " + ",".join(TABS))
    a = ap.parse_args()
    tabs = [t.strip() for t in a.tabs.split(",") if t.strip()]
    bad = [t for t in tabs if t not in TABS]
    if bad: raise SystemExit("unknown tab(s) %s; valid: %s" % (bad, ",".join(TABS)))
    if "Rocket League" in os.path.abspath(a.out):
        raise SystemExit("refusing to write into a Rocket League folder; write elsewhere and copy by hand with the game closed")
    src, dst = rlsave.Save.load(a.src), rlsave.Save.load(a.dst)
    for c in apply_tabs(src, dst, tabs):
        print("copied %-9s %-26s src#%d -> dst#%d" % c)
    dst.save(a.out)
    rlsave.Save.load(a.out)  # re-parse check
    print("wrote", a.out)
