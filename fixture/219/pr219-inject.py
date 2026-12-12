import os,sys,subprocess,runpy,json,pathlib
from unittest.mock import patch
root=pathlib.Path(sys.argv[1]);driver=root/'contract.py';mode=sys.argv[2]
faults={
 'signal':(-15,b'',None), 'stderr':(17,b'raw error\xff\n',None),
 'non-object':(8,b'[1]',None), 'no-exception':(9,b'{"reason":42}',None),
 'case':(1,b'{"case":"wrong receipt","exception":"ValueError","field":"bad"}',None),
 'assert-list':(1,b'{"exception":"AssertionError","tuple":[1,"x"]}',None),
 'assert-bool':(1,b'{"exception":"AssertionError","tuple":true,"detail":[1,"x"]}',None),
 'assert-text':(1,b'{"exception":"AssertionError","detail":"failed"}',None),
 'unknown':(1,b'{"exception":"Unknown","detail":32}',None),
 'key':(1,b'{"exception":"KeyError","key":"missing"}',None),
 'missing-detail':(1,b'{"exception":"AssertionError"}',None),
 'os':(1,b'{"exception":"OSError","errno":2,"path":"missing"}',None),
 'doc':(1,b'{"exception":"JSONDecodeError","document":"{"}',None),
 'valid-doc':(1,b'{"exception":"JSONDecodeError","document":"[]"}',None),
 'mock-object':(1,None,b'{"exception":"AssertionError","detail":"unexpected"}'),
 'mock-unknown':(1,None,b'{"exception":"Other","more":true}'),
 'mock-invalid-json':(1,None,b'{broken'), 'mock-invalid-utf':(1,None,b'\xff'),
 'mock-invalid-type':(1,None,b'[]'), 'mock-missing-kind':(1,None,b'{}'),
 'mock-missing-document':(1,None,b'{"exception":"JSONDecodeError"}'),
}
code,data,receipt=faults.get(mode,(0,b'',None))
def injected(cmd, **kwargs):
    if receipt is not None:
        pathlib.Path(cmd[3]).write_bytes(receipt)
    return subprocess.CompletedProcess(cmd,code,None,data)
argv=[str(driver),*(['--mock-gh','api'] if mode.startswith('mock-') else [str(root/'sample')])]
with patch.object(sys,'argv',argv),patch.object(subprocess,'run',injected):
    runpy.run_path(str(driver),run_name='__main__')
