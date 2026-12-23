# Prioridad de seguridad: CVE y CVSS

Pedido y aprobado por Alberto el 23 de diciembre de 2026. Construido en la 0.5.0. Entra en la edición gratuita.

## Qué responde

Qué driver conviene arreglar antes. No es un antivirus ni una auditoría completa.

## Orden

| Grupo | Regla |
|---|---|
| Primero | El fallo está en el catálogo de CISA de fallos usados en ataques, tenga la nota que tenga |
| Después | Hay un fallo publicado que afecta a la versión instalada. De mayor a menor CVSS |
| Al día | La versión instalada es igual o posterior a la corregida |
| Sin datos | No hay una lista fiable para ese driver. Se dice, y nunca se cuenta como «al día» |

La nota CVSS mide la gravedad, no la probabilidad. Por eso no manda sola: `CVE-2018-19320`, de un driver antiguo de Gigabyte, tiene un 7,8 y se ha usado en ataques; el aviso 2454 de Gigabyte tiene un 8,8 y no consta que se haya usado.

## De dónde salen los datos

| Fuente | Aporta | Condiciones |
|---|---|---|
| [Catálogo KEV de CISA](https://github.com/cisagov/kev-data) | Si se usa en ataques | Dominio público (CC0) |
| [Boletines de NVIDIA](https://github.com/NVIDIA/product-security) | Versiones afectadas y corregidas, CVE y CVSS, en CSAF | Falta revisar las condiciones de uso |
| [Registros CVE](https://github.com/CVEProject/cvelistV5) | CVE y CVSS | Falta revisar las condiciones de uso |
| Avisos de Gigabyte y otros fabricantes | Versión corregida | A mano: no publican un formato legible por programas |

La base NVD no basta: desde el 15 de abril de 2026 [solo completa los fallos prioritarios](https://www.nist.gov/news-events/news/2026/04/nist-updates-nvd-operations-address-record-cve-growth), y muchos drivers se quedan sin versión afectada ni nota.

## Cómo llega a la app

**Hoy (0.5.0):** la lista va dentro del programa, en `motor/avisos/avisos.json`. Se regenera con `herramientas/avisos.py` antes de cada versión. La app enseña su fecha y avisa si pasa de 30 días.

**Después**, cuando exista la clave de firma:

1. Una tarea diaria de GitHub reúne las fuentes en un único archivo, solo con los productos que Enchufa reconoce.
2. Se firma. La app no acepta una lista sin firma válida ni más antigua que la que ya tiene.
3. La app descarga la lista entera y compara dentro del PC. **Nadie recibe qué drivers tienes.**
4. Sin internet usa la última y dice de qué día es.

De las fuentes solo se copian datos: identificador, nota y versión corregida. Los textos son de Enchufa.

Cada producto lleva su propia regla para comparar versiones. Ejemplo: Windows llama `32.0.16.2147` al driver 621.47 de NVIDIA, y cada rama tiene su versión corregida.

## Riesgos

- **Falso «al día»:** es el peor error. Si la versión no se entiende o la rama no está en el boletín, va a «Sin datos».
- **Programas con módulos:** GIGABYTE Control Center puede estar al día y uno de sus módulos no. `CVE-2026-9492` afecta a `MBStorage`, que Windows enseña como «GIGABYTE Storage Library». Se compara aparte desde la 0.5.1.
- **Alarmar:** se explica qué pasa y qué hacer, sin rojo parpadeante ni prisas. Defender considera no deseado un programa que asusta para vender ([venta.md](venta.md)).
- **Avisos sin CVE:** algunos fabricantes publican el fallo antes de tener número. Se enlaza el aviso.
