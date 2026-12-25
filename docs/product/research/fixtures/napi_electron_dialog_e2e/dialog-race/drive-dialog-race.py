import os, pathlib, re, subprocess, time
root=pathlib.Path(os.environ['RACE_DIR'])
log=root/'electron.log'
pattern=re.compile(r'^\s*(0x[0-9a-f]+).*?\("electron" "Electron"\).*?([1-9][0-9]{2,})x([1-9][0-9]{2,})', re.M)
def visible():
    tree=subprocess.check_output(['xwininfo','-root','-tree'],text=True)
    return pattern.search(tree)
for _ in range(160):
    match=visible()
    if match and log.exists() and 'DIALOG_OPEN' in log.read_text(errors='replace'): break
    time.sleep(.25)
else: raise RuntimeError('no visible dialog')
window=match.group(1)
print('DIALOG_VISIBLE_BEFORE',window,flush=True)
(root/'trigger').write_text('visible\n')
for _ in range(160):
    if log.exists() and 'INTERVENING ' in log.read_text(errors='replace'): break
    time.sleep(.25)
else: raise RuntimeError('intervening send timed out')
match=visible()
if not match or match.group(1)!=window: raise RuntimeError('dialog window changed before approval')
print('DIALOG_VISIBLE_AFTER_INTERVENING',window,flush=True)
subprocess.run(['python3',os.environ['APPROVE_DRIVER']],check=True,timeout=20)
