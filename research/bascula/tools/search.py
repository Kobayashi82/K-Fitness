import sys, struct
sys.argv=[sys.argv[0]]
from oracle import Lib, run
lib=Lib('../private/apk-extract/lib/x86_64/libyolanda_calc.so')
target=dict(fat=21.8, sub=19.7, water=56.5, muscle=47.1, bone=2.48)
hits=[]
for r50 in range(500,600):
    for d in range(30,70):
        r500=r50-d
        p=run(lib,4,167.0,44,1,63.40,r50,r500)
        v=struct.unpack('<14d',bytes(lib.uc.mem_read(p,0x70)))
        vis=v[5]
        got=dict(fat=v[2],sub=v[4],water=v[6],muscle=v[9],bone=v[10])
        if all(abs(got[k]-target[k])<1e-6 for k in target):
            hits.append((r50,r500,round(vis,3)))
print(len(hits)); print(hits[:40])
