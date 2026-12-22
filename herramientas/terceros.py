"""Regenera TERCEROS.md, o con --comprobar falla si está desfasado."""
import json, pathlib, subprocess, sys

meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"]))
textos, lista = {}, []
for p in sorted((p for p in meta["packages"] if p["source"]), key=lambda p: p["name"]):
    lista.append(f"| {p['name']} | {p['version']} | {p['license']} |")
    carpeta = pathlib.Path(p["manifest_path"]).parent
    ficheros = sorted(f for f in carpeta.iterdir() if f.is_file() and f.name.lower().startswith(("license", "copying", "unlicense", "notice")) and "apache" not in f.name.lower())
    if not ficheros:
        sys.exit(f"{p['name']} no incluye el texto de su licencia: revísalo a mano")
    for f in ficheros:
        t = "\n".join(l.rstrip() for l in f.read_text(encoding="utf-8").strip().splitlines())
        textos.setdefault(t, []).append(p["name"])
s = "# Componentes de terceros\n\nEnchufa usa estos componentes al compilarse. Donde hay varias licencias a elegir se aplica MIT.\n\n| Componente | Versión | Licencia |\n|---|---|---|\n" + "\n".join(lista) + "\n"
for t, quien in textos.items():
    s += f"\n## {', '.join(dict.fromkeys(quien))}\n\n```text\n{t}\n```\n"
destino = pathlib.Path("TERCEROS.md")
if "--comprobar" in sys.argv:
    if destino.read_text(encoding="utf-8") != s:
        sys.exit("TERCEROS.md está desfasado: ejecuta herramientas/terceros.py")
else:
    destino.write_text(s, encoding="utf-8", newline="\n")
