"""Regenera motor/avisos/avisos.json con los fallos publicados de los productos que Enchufa reconoce.

Uso: python herramientas/avisos.py CARPETA_NVIDIA CARPETA_KEV
  CARPETA_NVIDIA  copia de https://github.com/NVIDIA/product-security
  CARPETA_KEV     copia de https://github.com/cisagov/kev-data

Solo se guardan datos: identificador, nota y versión corregida. Los textos los escribe Enchufa.
Si una fuente cambia de forma, falla en vez de publicar una lista a medias."""
import datetime, json, pathlib, re, sys

nvidia, kev = map(pathlib.Path, sys.argv[1:3])
raiz = pathlib.Path(__file__).resolve().parent
ID, VERSION = re.compile(r"CVE-\d{4}-\d{4,}"), re.compile(r"All driver versions prior to (\d{3}\.\d{2})\b")


def nota(cna):
    """La nota más reciente que da el fabricante, o None."""
    for tipo in ("cvssV4_0", "cvssV3_1", "cvssV3_0"):
        for m in cna.get("metrics", []):
            if tipo in m:
                return float(m[tipo]["baseScore"])
    return None


def geforce():
    avisos = []
    for ficha in sorted(nvidia.glob("20*/*/CVE-*.json")):
        boletin = ficha.parent.name
        cna = json.loads(ficha.read_text(encoding="utf-8"))["containers"]["cna"]
        cve = ficha.stem
        assert ID.fullmatch(cve), ficha
        for a in cna["affected"]:
            if a["product"] != "GeForce":
                continue
            for p in a.get("platforms", []):
                rama = re.fullmatch(r"Windows ?\(R(\d{3})\)", p)
                v = [VERSION.match(x["version"]) for x in a["versions"] if x["status"] == "affected"]
                # Otros productos GeForce, como NVIDIA App, llevan otra numeración.
                if rama and v and all(v):
                    avisos.append((boletin, int(rama[1]), v[0][1], cve, nota(cna)))
    salida = []
    for b in sorted({a[0] for a in avisos}, key=int):
        doc = json.loads(next(nvidia.glob(f"20*/{b}/{b}.json")).read_text(encoding="utf-8"))["document"]
        ramas = {}
        for _, r, v, cve, n in (a for a in avisos if a[0] == b):
            ramas.setdefault((r, v), {})[cve] = n
        salida.append({
            "nombre": f"NVIDIA {b}",
            "fecha": doc["tracking"]["initial_release_date"][:10],
            "fuente": f"https://nvidia.custhelp.com/app/answers/detail/a_id/{b}",
            "ramas": [{"rama": r, "corregida": v, "fallos": [{"id": c, "nota": n} for c, n in sorted(f.items())]} for (r, v), f in sorted(ramas.items())],
        })
    return salida


catalogo = json.loads((kev / "known_exploited_vulnerabilities.json").read_text(encoding="utf-8"))
en_ataques = {v["cveID"] for v in catalogo["vulnerabilities"]}
productos = json.loads((raiz / "avisos_manuales.json").read_text(encoding="utf-8"))["productos"]
gf = geforce()
assert len(en_ataques) > 1000 and gf and sum(len(r["fallos"]) for a in gf for r in a["ramas"]) > 50, "Alguna fuente ha cambiado"
productos.append({"clave": "geforce", "avisos": gf})
for p in productos:
    for a in p["avisos"]:
        datetime.date.fromisoformat(a["fecha"])
        for r in a["ramas"]:
            for f in r["fallos"]:
                f["ataques"] = f["id"] in en_ataques
salida = {"fecha": datetime.date.fromisoformat(catalogo["dateReleased"][:10]).isoformat(), "productos": productos}
destino = raiz.parent / "motor" / "avisos" / "avisos.json"
destino.write_text(json.dumps(salida, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
for p in productos:
    print(p["clave"], [(a["nombre"], a["fecha"], [(r.get("rama"), r["corregida"], len(r["fallos"])) for r in a["ramas"]]) for a in p["avisos"]])
print("Lista del", salida["fecha"], destino.stat().st_size, "bytes")
