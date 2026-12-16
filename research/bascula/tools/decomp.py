import sys
from androguard.misc import AnalyzeDex
from androguard.decompiler.decompiler import DecompilerDAD
h, d, dx = AnalyzeDex(sys.argv[1])
targets = sys.argv[2:]
for c in d.get_classes():
    n = c.get_name()
    if any(t in n for t in targets):
        print("="*20, n)
        try:
            print(c.get_source())
        except Exception as e:
            print("ERR", e)
