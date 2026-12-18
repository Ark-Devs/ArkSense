#!/usr/bin/env python3
"""Checks an MSI's tables for the ordering mistakes Windows Installer rejects
(the ICE checks need Windows; these are the ones that bit us).
usage: check_msi.py FILE.msi"""
import os, subprocess, sys, tempfile

msi = sys.argv[1]
d = tempfile.mkdtemp()
subprocess.run(["msidump", "-d", d, "-t", msi], check=True, capture_output=True)

def table(name):
    p = os.path.join(d, name + ".idt")
    if not os.path.exists(p):
        return []
    rows = open(p, encoding="utf-8", errors="replace").read().split("\r\n" if "\r\n" in open(p, errors="replace").read() else "\n")[3:]
    return [r.split("\t") for r in rows if r.strip()]

bad = []
props = [r[0] for r in table("Property")]
dups = {p for p in props if props.count(p) > 1}
if dups: bad.append(f"duplicate properties: {dups}")
ca = {r[0]: (int(r[1]), r[2], r[3]) for r in table("CustomAction")}
files = {r[0] for r in table("File")}
for seqname in ["InstallExecuteSequence", "InstallUISequence", "AdminExecuteSequence"]:
    seq = {r[0]: int(r[2]) for r in table(seqname) if len(r) > 2 and r[2].strip().lstrip("-").isdigit()}
    nums = sorted(seq.values())
    if len(nums) != len(set(nums)): bad.append(f"{seqname}: two actions share a number")
    if seqname != "InstallExecuteSequence":
        for a in seq:
            if a in ca and ca[a][0] & 0x400: bad.append(f"{seqname}: deferred {a} not allowed here")
        continue
    ii, iv, fin = seq.get("InstallInitialize"), seq.get("InstallValidate"), seq.get("InstallFinalize")
    rep = seq.get("RemoveExistingProducts")
    if rep is not None:
        between = iv < rep < ii
        after = [s for a, s in seq.items() if a in ("InstallInitialize", "InstallExecute", "InstallExecuteAgain", "InstallFinalize")]
        straight_after = any(rep > s and not any(s < o < rep for o in seq.values()) for s in after)
        if not (between or straight_after):
            bad.append(f"RemoveExistingProducts at {rep} is not between InstallValidate and InstallInitialize or straight after a script action (error 2613)")
    for a, s in seq.items():
        if a in ca:
            t, src, _ = ca[a]
            if t & 0x400 and not (ii < s < fin): bad.append(f"deferred {a} at {s} is outside InstallInitialize..InstallFinalize")
            base = t & 0x3F
            if base == 18 and src not in files: bad.append(f"{a} runs file {src}, which isn't in the File table")
            if base == 50 and src not in props: bad.append(f"{a} runs property {src}, which isn't set")
        elif a not in ("InstallInitialize",) and a.startswith("CA_"):
            bad.append(f"{a} is sequenced but not defined")
print("\n".join(bad) if bad else "MSI tables look right: sequence order, deferred steps and sources check out.")
sys.exit(1 if bad else 0)
