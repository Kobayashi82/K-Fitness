# Protocolo de la báscula

Báscula Rowenta **Goodvibes Life +** (ref. BR9627F0, Type 1032), fabricada para Groupe SEB por Yolanda (Qingniu,
"QN"). La app oficial es Goodvibes (`com.groupeseb.ext.yolanda`). Todo lo de aquí se ha comprobado con la báscula
real desde el PC (Windows, Bluetooth LE) el 1 de diciembre de 2026.

## Anuncio Bluetooth

| Campo | Valor |
|---|---|
| Nombre | `SEB-Scale` |
| Servicio anunciado | `0xFFE0` |
| Datos de fabricante (ID `0xFFFF`) | `0D 2C` `01` `xx` `xx` + MAC al revés (6 bytes) |

- `0D2C` es el **modelo interno**. En el catálogo de la app (`assets/device_models.json`) corresponde a
  "Goodvibes Life +", **method 4**.
- Los dos bytes `xx` cambian con el estado de la báscula (despierta, midiendo…). El peso **no** va en el anuncio.

## Servicios GATT

| Servicio | Característica | Uso |
|---|---|---|
| `FFF0` | `FFF1` (notify) | La báscula envía tramas |
| `FFF0` | `FFF2` (write) | El PC envía comandos (**con confirmación**) |
| `AE00` | `AE01` / `AE02` | Probablemente actualización de firmware. No se usa |
| `180F`, `180A` | — | Batería e información del dispositivo |

En Windows hay que pedir los servicios sin caché (`use_cached_services = false`); si no, a veces no aparece `FFF0`.

## Formato de trama

```
op  len  FF  datos…  cs
```

- `op`: tipo de trama. `len`: longitud total. `FF`: tipo de protocolo.
- `cs`: suma de todos los bytes anteriores, quedándose con el byte bajo.

## Conversación

1. El PC se suscribe a `FFF1`. La báscula repite la trama **`0x12`** (información) cada ~200 ms hasta que se configura.
2. El PC envía por `FFF2`, **con confirmación** (sin ella la báscula lo ignora):
   - Configuración (kg): `13 09 FF 01 10 00 00 00 00 cs`
   - Hora: `02 t0 t1 t2 t3`. `t` = segundos Unix − 946702800, en little endian.
3. La báscula envía `0x14` → el PC responde la hora: `20 08 FF t0 t1 t2 t3 cs`.
4. La báscula envía `0x21` → el PC responde:
   - `A0 0D 04 FE 00 00 00 00 00 00 00 00 cs`
   - `A0 0D 02 01 00 08 00 21 06 B8 04 02 cs`
   - Petición de las pesadas guardadas: `22 06 FF 00 03 cs`
5. La báscula devuelve las **pesadas guardadas** (`0x23`) y después empieza a medir (`0x10`).

## Medida en directo (`0x10`)

```
10 0C FF  PP PP  EE  R1 R1  R2 R2  00  cs
```

| Bytes | Significado |
|---|---|
| `PP PP` | Peso, big endian, en centésimas de kg (`19 64` = 6500 = 65,00 kg) |
| `EE` | Estado: `00` midiendo · `01` estable · `11` midiendo impedancia |
| `R1 R1` | Impedancia a 50 kHz (Ω), big endian. Llega ~2 s después del peso estable |
| `R2 R2` | Impedancia a 500 kHz (Ω). El method 4 no la usa |

Sin impedancia (si no estás descalzo o no pisas bien los electrodos) `R1` y `R2` son 0, y la app solo muestra peso e
IMC.

## Pesadas guardadas (`0x23`)

```
23 14 FF  NN II  T T T T  PP PP  R1 R1  R2 R2  00 00 00 00  cs
```

- `NN`: total de registros. `II`: número de este registro.
- `T`: hora en la época de la báscula (little endian). Salió desplazada 13 h respecto a la real. Sin resolver.
- `PP`, `R1`, `R2`: igual que en `0x10`.

La báscula guarda las pesadas que hace sin conexión y las entrega al conectarse, así que no hace falta que el PC esté
escuchando en el momento de pesarse.

## Composición corporal

La báscula solo mide **peso e impedancia**. La grasa, el agua, el músculo, etc. los calcula la app con la librería
nativa de Yolanda (`libyolanda_calc.so`):

```
algorithmWithSecAthlete(method, altura_cm, edad, sexo(1 = hombre), peso_kg, r50, r500, tipo_usuario, ajuste_proteína)
```

La app llama con `method = 4`, `tipo_usuario = 0` (sin modo atleta) y `ajuste_proteína = 0`.

Resultado (estructura `QNData`):

| Offset | Campo | Notas |
|---|---|---|
| `0x00` | Peso | |
| `0x08` | IMC | |
| `0x10` | Grasa % | |
| `0x18` | Masa magra kg | |
| `0x20` | Grasa subcutánea % | |
| `0x28` | Grasa visceral | La app la **trunca** (5,97 → 5) |
| `0x30` | Agua % | |
| `0x38` | Metabolismo basal (int) | |
| `0x40` | Músculo % | |
| `0x48` | Masa muscular kg | |
| `0x50` | Masa ósea kg | |
| `0x58` | Proteína % | |
| `0x60` | Puntuación | |
| `0x68` | Edad corporal (int) | |
| `0x6C` | Forma corporal (int) | |

**Validación:** con 63,40 kg, 167 cm, 44 años, hombre y r50 = 551 Ω, el oráculo da exactamente lo mismo que la app
(grasa 21,8 · subcutánea 19,7 · agua 56,5 · masa muscular 47,10 · masa ósea 2,48).

## Herramientas (`research/bascula/tools`)

| Script | Qué hace |
|---|---|
| `scale_test.py` | Conecta con la báscula, hace la conversación y muestra las tramas decodificadas |
| `oracle.py` | Ejecuta la librería original emulando la CPU (Unicorn) para obtener los valores de referencia |
| `search.py` | Busca qué impedancia reproduce unos valores de la app |
| `disasm.py` | Desensambla funciones de la librería con constantes y llamadas anotadas |
| `decomp.py` | Descompila clases del APK (androguard) |

`research/bascula/private/` (APK, librerías extraídas, descompilados, logs) no se sube a git: es código de Rowenta/Yolanda.
