"""Escribe LICENCIAS-BIBLIOTECAS.txt con las bibliotecas que acaban dentro del .exe. Uso: python paquete/licencias.py"""
import json, pathlib, re, subprocess

raiz = pathlib.Path(__file__).resolve().parent.parent
def cargo(*a):
    return subprocess.run(["cargo", *a], cwd=raiz, capture_output=True, check=True).stdout.decode("utf8")

destino = "x86_64-pc-windows-msvc"
usadas = set(re.findall(r"^(\S+) v(\S+)", cargo("tree", "-e", "normal", "--target", destino, "--prefix", "none", "--locked"), re.M))
paquetes = json.loads(cargo("metadata", "--format-version", "1", "--locked", "--filter-platform", destino))["packages"]
lista, textos, sin = [], {}, []
for p in sorted(paquetes, key=lambda p: p["name"]):
    if (p["name"], p["version"]) not in usadas or p["name"] == "admintareas":
        continue
    nombre = f'{p["name"]} {p["version"]}'
    lista.append(f'{nombre} | {p["license"] or p["license_file"]} | {p["repository"] or ""}')
    carpeta = pathlib.Path(p["manifest_path"]).parent
    archivos = [a for a in sorted(carpeta.rglob("*")) if a.is_file() and re.match(r"(licen[sc]e|copying|copyright|notice|unlicense|ofl|ufl)", a.name, re.I) and a.suffix.lower() in ("", ".txt", ".md") or a.is_file() and re.search(r"(OFL|UFL)\.txt$", a.name)]
    if not archivos:
        assert "Apache-2.0" in p["license"], nombre
        sin.append(nombre)
    for a in archivos:
        t = "\n".join(l.rstrip() for l in a.read_text("utf8", "replace").strip().splitlines())
        textos.setdefault(t, set()).add(nombre)
v = ["Bibliotecas incluidas en Sereno / Libraries included in Sereno", "", *lista, "", "También incluye la biblioteca estándar de Rust | MIT OR Apache-2.0 | https://github.com/rust-lang/rust"]
if sin:
    v += ["", "Sin texto de licencia propio en su paquete. Se usan con la licencia Apache-2.0, cuyo texto está más abajo:", ", ".join(sin)]
for t, quien in textos.items():
    v += ["", "=" * 100, ", ".join(sorted(quien)), "-" * 100, t]
(raiz / "paquete" / "LICENCIAS-BIBLIOTECAS.txt").write_text("\n".join(v) + "\n", "utf8", newline="\n")
print(len(lista), "bibliotecas;", len(textos), "textos; sin texto:", sin)
