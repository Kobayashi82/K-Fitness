"""
Oráculo: ejecuta libyolanda_calc.so (x86_64, Android) emulando la CPU con Unicorn,
para obtener exactamente los mismos resultados que la app Goodvibes.

  uv run --with unicorn --with pyelftools python -I oracle.py [lib.so] metodo altura edad sexo(1=hombre) peso r50 r500 [tipo] [ajuste]

  Ejemplo: uv run --with unicorn --with pyelftools python oracle.py 4 167 44 1 63.40 551 508
"""
import math
import struct
import sys

from elftools.elf.elffile import ELFFile
from unicorn import Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import *

PAGE = 0x1000
STUB_BASE = 0x7000_0000
HEAP_BASE = 0x6000_0000
STACK_BASE = 0x5000_0000
STACK_SIZE = 0x10_0000
SENTINEL = 0x4FFF_F000


def align_down(x): return x & ~(PAGE - 1)
def align_up(x): return (x + PAGE - 1) & ~(PAGE - 1)


class Lib:
    def __init__(self, path):
        self.data = open(path, 'rb').read()
        self.elf = ELFFile(open(path, 'rb'))
        self.uc = Uc(UC_ARCH_X86, UC_MODE_64)
        self.syms = {}
        self.stubs = {}   # addr -> name
        self.heap = HEAP_BASE
        self._load()

    def _load(self):
        uc, elf = self.uc, self.elf
        hi = 0
        for seg in elf.iter_segments():
            if seg['p_type'] == 'PT_LOAD':
                hi = max(hi, seg['p_vaddr'] + seg['p_memsz'])
        uc.mem_map(0, align_up(hi), UC_PROT_ALL)
        for seg in elf.iter_segments():
            if seg['p_type'] == 'PT_LOAD':
                uc.mem_write(seg['p_vaddr'], self.data[seg['p_offset']:seg['p_offset'] + seg['p_filesz']])
        ds = elf.get_section_by_name('.dynsym')
        for s in ds.iter_symbols():
            if s.name and s['st_shndx'] != 'SHN_UNDEF':
                self.syms[s.name] = s['st_value']
        uc.mem_map(STUB_BASE, 0x10000, UC_PROT_ALL)
        uc.mem_map(HEAP_BASE, 0x100_0000, UC_PROT_ALL)
        uc.mem_map(STACK_BASE, STACK_SIZE, UC_PROT_ALL)
        uc.mem_map(SENTINEL, PAGE, UC_PROT_ALL)
        nstub = 0
        for secname in ('.rela.dyn', '.rela.plt'):
            sec = elf.get_section_by_name(secname)
            if not sec:
                continue
            for r in sec.iter_relocations():
                t = r['r_info_type']; where = r['r_offset']
                if t == 8:  # RELATIVE
                    uc.mem_write(where, struct.pack('<Q', r['r_addend']))
                elif t in (1, 6, 7):  # 64, GLOB_DAT, JUMP_SLOT
                    sym = ds.get_symbol(r['r_info_sym'])
                    if sym['st_shndx'] != 'SHN_UNDEF':
                        val = sym['st_value'] + (r['r_addend'] if t == 1 else 0)
                    else:
                        val = STUB_BASE + nstub * 16; nstub += 1
                        self.stubs[val] = sym.name
                        uc.mem_write(val, b'\xc3')  # ret (lo gestiona el hook)
                    uc.mem_write(where, struct.pack('<Q', val))
        uc.hook_add(UC_HOOK_CODE, self._stub_hook, begin=STUB_BASE, end=STUB_BASE + 0x10000)

    # ---- funciones externas (libc / libm)
    def _stub_hook(self, uc, addr, size, _):
        name = self.stubs.get(addr)
        if name is None:
            return
        rd = lambda r: uc.reg_read(r)
        x0 = struct.unpack('<d', struct.pack('<Q', rd(UC_X86_REG_XMM0) & (2**64 - 1)))[0]
        x1 = struct.unpack('<d', struct.pack('<Q', rd(UC_X86_REG_XMM1) & (2**64 - 1)))[0]
        setd = lambda v: uc.reg_write(UC_X86_REG_XMM0, struct.unpack('<Q', struct.pack('<d', v))[0])
        f = {
            'pow': lambda: setd(math.pow(x0, x1)), 'exp': lambda: setd(math.exp(x0)),
            'log': lambda: setd(math.log(x0)), 'log10': lambda: setd(math.log10(x0)),
            'sqrt': lambda: setd(math.sqrt(x0)), 'floor': lambda: setd(math.floor(x0)),
            'ceil': lambda: setd(math.ceil(x0)), 'round': lambda: setd(float(math.floor(abs(x0) + 0.5)) * (1 if x0 >= 0 else -1)),
            'fabs': lambda: setd(abs(x0)), 'fmod': lambda: setd(math.fmod(x0, x1)),
            'rint': lambda: setd(float(round(x0))), 'trunc': lambda: setd(float(math.trunc(x0))),
        }
        if name in ('malloc', 'calloc'):
            n = rd(UC_X86_REG_RDI) if name == 'malloc' else rd(UC_X86_REG_RDI) * rd(UC_X86_REG_RSI)
            p = self.heap; self.heap += (n + 15) & ~15
            uc.mem_write(p, bytes(n)); uc.reg_write(UC_X86_REG_RAX, p)
        elif name == 'free':
            pass
        elif name == 'memset':
            uc.mem_write(rd(UC_X86_REG_RDI), bytes([rd(UC_X86_REG_RSI) & 0xFF]) * rd(UC_X86_REG_RDX))
            uc.reg_write(UC_X86_REG_RAX, rd(UC_X86_REG_RDI))
        elif name == 'memcpy':
            uc.mem_write(rd(UC_X86_REG_RDI), bytes(uc.mem_read(rd(UC_X86_REG_RSI), rd(UC_X86_REG_RDX))))
            uc.reg_write(UC_X86_REG_RAX, rd(UC_X86_REG_RDI))
        elif name in f:
            f[name]()
        elif name in ('__android_log_print', '__stack_chk_fail', 'printf'):
            pass
        else:
            raise RuntimeError(f"función externa sin implementar: {name}")
        self.calls.append(name)

    def call(self, name, ints=(), dbls=(), stack=()):
        uc = self.uc
        self.calls = []
        for reg, v in zip((UC_X86_REG_RDI, UC_X86_REG_RSI, UC_X86_REG_RDX, UC_X86_REG_RCX, UC_X86_REG_R8, UC_X86_REG_R9), ints):
            uc.reg_write(reg, v & (2**64 - 1))
        for i, v in enumerate(dbls):
            uc.reg_write(UC_X86_REG_XMM0 + i, struct.unpack('<Q', struct.pack('<d', v))[0])
        sp = STACK_BASE + STACK_SIZE - 0x1000
        for v in reversed(stack):
            sp -= 8; uc.mem_write(sp, struct.pack('<q', v))
        sp -= 8; uc.mem_write(sp, struct.pack('<Q', SENTINEL))
        uc.reg_write(UC_X86_REG_RSP, sp)
        uc.reg_write(UC_X86_REG_FS, 0)
        uc.emu_start(self.syms[name], SENTINEL)
        return uc.reg_read(UC_X86_REG_RAX)

    def doubles(self, ptr, n):
        return struct.unpack(f'<{n}d', bytes(self.uc.mem_read(ptr, n * 8)))

    def ints(self, ptr, n):
        return struct.unpack(f'<{n}i', bytes(self.uc.mem_read(ptr, n * 4)))


FIELDS = {  # desplazamiento en QNData → campo (validado contra Goodvibes)
    0x00: 'peso', 0x08: 'imc', 0x10: 'grasa %', 0x18: 'masa magra kg', 0x20: 'grasa subcutánea %',
    0x28: 'grasa visceral (la app trunca)', 0x30: 'agua %', 0x38: 'metabolismo basal (int)', 0x40: 'músculo %',
    0x48: 'masa muscular kg', 0x50: 'masa ósea kg', 0x58: 'proteína %', 0x60: 'puntuación',
    0x68: 'edad corporal (int) + forma corporal (int)',
}


DEFAULT_LIB = str(__import__('pathlib').Path(__file__).resolve().parent.parent / 'private' / 'apk-extract' / 'lib' / 'x86_64' / 'libyolanda_calc.so')


def run(lib, method, height, age, sex, weight, r50, r500, utype=0, adjust=0):
    # algorithmWithSecAthlete(edi=método, xmm0=altura, esi=edad, edx=sexo, xmm1=peso, ecx=r50, r8d=r500, r9d=tipo, pila=ajuste)
    return lib.call('algorithmWithSecAthlete',
                    ints=(method, age, sex, r50, r500, utype), dbls=(height, weight), stack=(adjust,))


if __name__ == '__main__':
    a = sys.argv[1:]
    lib = Lib(a.pop(0) if a and a[0].endswith('.so') else DEFAULT_LIB)
    method, height, age, sex, weight, r50, r500 = int(a[0]), float(a[1]), int(a[2]), int(a[3]), float(a[4]), int(a[5]), int(a[6])
    utype = int(a[7]) if len(a) > 7 else 0
    adjust = int(a[8]) if len(a) > 8 else 0
    p = run(lib, method, height, age, sex, weight, r50, r500, utype, adjust)
    print("llamadas externas:", sorted(set(lib.calls)))
    raw = bytes(lib.uc.mem_read(p, 0x70))
    for off in range(0, 0x70, 8):
        d = struct.unpack('<d', raw[off:off + 8])[0]
        i0, i1 = struct.unpack('<ii', raw[off:off + 8])
        print(f"+{off:#04x}  {FIELDS.get(off, '?'):<36} dbl={d:<14.6g} ints=({i0}, {i1})")
