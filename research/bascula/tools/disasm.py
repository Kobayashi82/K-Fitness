import sys, struct
from elftools.elf.elffile import ELFFile
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from capstone.x86 import X86_OP_MEM, X86_REG_RIP

path = sys.argv[1]
data = open(path, 'rb').read()
elf = ELFFile(open(path, 'rb'))
syms = {}
for sec in ('.dynsym', '.symtab'):
    s = elf.get_section_by_name(sec)
    if s:
        for x in s.iter_symbols():
            if x.name and x['st_value']:
                syms[x.name] = (x['st_value'], x['st_size'])
addr2name = {v[0]: k for k, v in syms.items()}
plt = {}
try:
    rp = elf.get_section_by_name('.rela.plt'); ds = elf.get_section_by_name('.dynsym')
    pltsec = elf.get_section_by_name('.plt')
    for i, r in enumerate(rp.iter_relocations()):
        plt[pltsec['sh_addr'] + 16 + 16 * i] = ds.get_symbol(r['r_info_sym']).name
except Exception:
    pass


def off(va):
    for seg in elf.iter_segments():
        if seg['p_type'] == 'PT_LOAD' and seg['p_vaddr'] <= va < seg['p_vaddr'] + seg['p_filesz']:
            return va - seg['p_vaddr'] + seg['p_offset']


md = Cs(CS_ARCH_X86, CS_MODE_64); md.detail = True
for name in sys.argv[2:]:
    a, sz = syms[name]
    print(f"===== {name} @{a:#x} size {sz}")
    for ins in md.disasm(data[off(a):off(a) + sz], a):
        note = ''
        for op in ins.operands:
            if op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP:
                t = ins.address + ins.size + op.mem.disp
                o = off(t)
                if o is not None:
                    st = data[o:o + 48].split(bytes(1))[0]
                    if len(st) >= 2 and all(32 <= c < 127 for c in st):
                        note = f'  ; "{st.decode()}"'
                    else:
                        note = f'  ; [{t:#x}] dbl={struct.unpack("<d", data[o:o + 8])[0]!r}'
        if ins.mnemonic in ('call', 'jmp') and ins.op_str.startswith('0x'):
            t = int(ins.op_str, 16); n = addr2name.get(t) or plt.get(t)
            if n:
                note = f'  ; {n}'
        print(f"{ins.address:#7x}: {ins.mnemonic:8} {ins.op_str}{note}")
