from pathlib import Path
import zipfile,subprocess,sys,os,shutil,difflib
root=Path(sys.argv[1]).resolve();old=Path(sys.argv[2]);new=Path(sys.argv[3])
root.mkdir(exist_ok=True);(root/'product').touch()
asset='chrono-pr-macos-aarch64' if sys.platform=='darwin' else 'chrono-pr-linux-x86_64'
for case in ['checksum','missing-asset','invalid-archive','unsupported-before-valid','unsupported-after-args']:
    receipts=[]
    for src in [old,new]:
        path=root/'contract.py'
        if case.startswith('unsupported'):
            shutil.copy(src,path)
            args=['-c','import platform,runpy,sys;sys.argv=sys.argv[1:];platform.machine=lambda:"unknown-machine";runpy.run_path(sys.argv[0],run_name="__main__")',str(path)]
        elif case=='invalid-archive':
            path.write_bytes(b'PK\x03corrupt\0');args=[str(path)]
        else:
            with zipfile.ZipFile(src) as source,zipfile.ZipFile(path,'w') as target:
                for m in source.infolist():
                    data=source.read(m)
                    if m.filename==asset:
                        if case=='missing-asset':continue
                        data=b'wrong asset'
                    target.writestr(m,data)
            args=[str(path)]
        if case=='unsupported-after-args':args+=['--bad']
        else:args+=[str(root/'product')]
        run=subprocess.run([sys.executable,'-I','-B',*args],cwd=root,capture_output=True)
        receipts.append((run.returncode,run.stdout,run.stderr))
    same=receipts[0]==receipts[1];print(case,same)
    if not same:
        print('\n'.join(difflib.unified_diff(receipts[0][2].decode(errors='replace').splitlines(),receipts[1][2].decode(errors='replace').splitlines())),file=sys.stderr)
        sys.exit(1)
