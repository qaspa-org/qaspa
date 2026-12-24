import pathlib, subprocess, time
root=pathlib.Path("/tmp/qaspa-dialog")
log=root/"wallet-preview-dialog.log"
for seq, name in [(1,"press.py"),(2,"press_approve.py")]:
    expected=f"DIALOG_OPEN {{\"sequence\":{seq}}}"
    for i in range(240):
        if log.exists() and expected in log.read_text(errors="replace"): break
        time.sleep(.25)
    else: raise RuntimeError(f"dialog {seq} did not open")
    print("AUTOMATING_DIALOG",seq,flush=True)
    subprocess.run(["python3",str(root/name)],check=True,timeout=20)
