//! Junta los procesos de una misma aplicación. Reglas:
//! - un proceso va con su padre si es el mismo programa o está instalado en la misma carpeta de aplicación;
//! - las consolas y las ventanas web de Edge van con quien las abrió;
//! - lo que un programa abre pero es de otro (un lanzador, un explorador) queda aparte.

use std::collections::HashMap;

pub struct Nodo<'a> {
    pub pid: u32,
    pub padre: u32,
    pub creado: i64,
    pub nombre: &'a str,
    pub ruta: &'a str,
}

/// Carpetas de fabricante o de paso: dentro hay varias aplicaciones distintas.
const VARIAS: [&str; 15] = ["microsoft", "google", "adobe", "common files", "nvidia corporation", "jetbrains", "windowsapps", "programs", "packages", "epic games", "mozilla", "amd", "intel", "temp", "ubisoft"];
const RAICES: [&str; 6] = ["\\program files\\", "\\program files (x86)\\", "\\appdata\\local\\", "\\appdata\\roaming\\", "\\appdata\\locallow\\", "\\programdata\\"];
const DE_WINDOWS: [&str; 6] = ["explorer.exe", "svchost.exe", "services.exe", "winlogon.exe", "wininit.exe", "sihost.exe"];

/// Carpeta de la aplicación, en minúsculas. `None` para lo que es de Windows.
fn carpeta(ruta: &str) -> Option<String> {
    let r = ruta.to_lowercase();
    if r.is_empty() || es_de_windows(&r) {
        return None;
    }
    let hasta = |inicio: usize, trozos: usize| {
        let fin = r[inicio..].match_indices('\\').nth(trozos - 1).map(|(i, _)| inicio + i);
        fin.map(|f| r[..f].to_string())
    };
    if let Some(i) = r.find("\\steamapps\\common\\") {
        return hasta(i + "\\steamapps\\common\\".len(), 1);
    }
    for raiz in RAICES {
        if let Some(i) = r.find(raiz) {
            let mut inicio = i + raiz.len();
            while let Some(f) = r[inicio..].find('\\').filter(|f| VARIAS.contains(&&r[inicio..inicio + f])) {
                inicio += f + 1;
            }
            return hasta(inicio, 1).or_else(|| r.rfind('\\').map(|f| r[..f].into()));
        }
    }
    r.rfind('\\').map(|f| r[..f].into())
}

pub fn es_de_windows(ruta: &str) -> bool {
    let r = ruta.as_bytes();
    r.len() > 11 && r[1] == b':' && r[2..11].eq_ignore_ascii_case(b"\\windows\\")
}

/// Programas que ejecutan cosas de otros: dos a la vez no son la misma aplicación, y cerrar uno no debe cerrar el resto.
const PRESTADOS: [&str; 24] = ["svchost.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "python.exe", "pythonw.exe", "node.exe", "java.exe", "javaw.exe", "bash.exe", "sh.exe", "wscript.exe", "cscript.exe", "mshta.exe", "rundll32.exe", "dllhost.exe", "conhost.exe", "openconsole.exe", "ruby.exe", "perl.exe", "deno.exe", "bun.exe", "wsl.exe", "msedgewebview2.exe"];

pub fn prestado(nombre: &str) -> bool {
    PRESTADOS.iter().any(|x| x.eq_ignore_ascii_case(nombre))
}

/// Qué está ejecutando uno de esos: el primer trozo de la orden que parece un archivo suyo.
pub fn guion(orden: &str) -> Option<String> {
    let trozos = orden.split('"').enumerate().flat_map(|(i, t)| if i % 2 == 1 { vec![t] } else { t.split_whitespace().collect() });
    trozos.skip(1).find_map(|t| {
        let n = t.rsplit(['\\', '/']).next()?;
        let (_, fin) = n.rsplit_once('.')?;
        ["py", "pyw", "js", "mjs", "cjs", "ts", "ps1", "bat", "cmd", "jar", "sh", "vbs", "rb", "pl", "dll"].contains(&fin.to_lowercase().as_str()).then(|| n.to_string())
    })
}

fn van_juntos(hijo: &Nodo, padre: &Nodo) -> bool {
    let (h, p) = (hijo.nombre.to_lowercase(), padre.nombre.to_lowercase());
    if h == "svchost.exe" || DE_WINDOWS.contains(&p.as_str()) && h != p {
        return false;
    }
    if ["conhost.exe", "openconsole.exe", "msedgewebview2.exe", "werfault.exe"].contains(&h.as_str()) {
        return true;
    }
    if hijo.ruta.is_empty() || padre.ruta.is_empty() {
        return false;
    }
    hijo.ruta.eq_ignore_ascii_case(padre.ruta) || carpeta(hijo.ruta).is_some_and(|c| Some(c) == carpeta(padre.ruta))
}

/// Para cada proceso, la clave de su grupo. No cambia mientras la aplicación siga abierta.
pub fn agrupar(v: &[Nodo]) -> Vec<String> {
    let donde: HashMap<u32, usize> = v.iter().enumerate().map(|(i, n)| (n.pid, i)).collect();
    (0..v.len())
        .map(|mut i| {
            // El tope corta los círculos que puede dejar un número de proceso reutilizado.
            for _ in 0..64 {
                let Some(&p) = donde.get(&v[i].padre) else { break };
                if p == i || v[p].creado > v[i].creado || !van_juntos(&v[i], &v[p]) {
                    break;
                }
                i = p;
            }
            let raiz = &v[i];
            let aparte = raiz.ruta.is_empty() || prestado(raiz.nombre);
            if aparte { format!("{}:{}", raiz.pid, raiz.creado) } else { raiz.ruta.to_lowercase() }
        })
        .collect()
}

/// El proceso y todo lo que cuelga de él, primero los hijos más lejanos.
pub fn arbol(pid: u32, v: &[(u32, u32, i64)]) -> Vec<u32> {
    let mut salida = vec![];
    let mut cola: Vec<_> = v.iter().filter(|x| x.0 == pid).copied().collect();
    while let Some(x) = cola.pop() {
        if salida.contains(&x.0) {
            continue;
        }
        salida.push(x.0);
        // Un hijo nunca es más viejo que su padre: si lo es, el número del padre se ha reutilizado.
        cola.extend(v.iter().filter(|h| h.1 == x.0 && h.0 != 0 && h.2 >= x.2));
    }
    salida.reverse();
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn n<'a>(pid: u32, padre: u32, ruta: &'a str) -> Nodo<'a> {
        Nodo { pid, padre, creado: pid as i64, nombre: ruta.rsplit('\\').next().unwrap(), ruta }
    }

    #[test]
    fn carpetas() {
        let c = |r| carpeta(r).unwrap_or_default();
        assert_eq!(c("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"), "c:\\program files\\google\\chrome");
        assert_eq!(c("C:\\Users\\a\\AppData\\Local\\Discord\\app-1.0\\Discord.exe"), "c:\\users\\a\\appdata\\local\\discord");
        assert_eq!(c("C:\\Users\\a\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe"), "c:\\users\\a\\appdata\\local\\programs\\microsoft vs code");
        assert_eq!(c("C:\\Program Files (x86)\\Steam\\steamapps\\common\\Portal\\bin\\portal.exe"), "c:\\program files (x86)\\steam\\steamapps\\common\\portal");
        assert_eq!(c("D:\\Juegos\\x.exe"), "d:\\juegos");
        assert_eq!(c("C:\\Windows\\System32\\cmd.exe"), "");
        assert!(!es_de_windows("D:\\Mis\\windows\\x.exe") && !es_de_windows("ñ"));
    }

    #[test]
    fn grupos() {
        let v = [
            n(10, 1, "C:\\Windows\\explorer.exe"),
            n(20, 10, "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"),
            n(21, 20, "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"),
            n(22, 20, "C:\\Program Files\\Google\\Chrome\\Application\\1\\chrome_crashpad.exe"),
            n(30, 10, "D:\\Veloz\\rustyfiles.exe"),
            n(31, 30, "D:\\Otro\\cc.exe"),
            n(40, 10, "C:\\Program Files (x86)\\Steam\\steam.exe"),
            n(41, 40, "C:\\Program Files (x86)\\Steam\\bin\\steamwebhelper.exe"),
            n(42, 40, "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Portal\\portal.exe"),
            n(50, 31, "C:\\Windows\\System32\\conhost.exe"),
            n(60, 5, "C:\\Windows\\System32\\svchost.exe"),
            n(61, 5, "C:\\Windows\\System32\\svchost.exe"),
            n(62, 60, "C:\\Program Files (x86)\\Microsoft\\EdgeWebView\\Application\\msedgewebview2.exe"),
        ];
        let g = agrupar(&v);
        let junto = |a: u32, b: u32| g[v.iter().position(|x| x.pid == a).unwrap()] == g[v.iter().position(|x| x.pid == b).unwrap()];
        assert!(junto(20, 21) && junto(20, 22) && junto(40, 41) && junto(31, 50));
        assert!(!junto(10, 20) && !junto(30, 31) && !junto(40, 42) && !junto(60, 61) && !junto(60, 62));
    }

    #[test]
    fn cada_guion_por_su_lado() {
        let v = [n(1, 0, "C:\\Py\\python.exe"), n(2, 0, "C:\\Py\\python.exe"), n(3, 1, "C:\\Py\\python.exe")];
        let g = agrupar(&v);
        assert!(g[0] != g[1] && g[0] == g[2]);
        assert_eq!(guion("\"C:\\Mi Py\\python.exe\" -u \"D:\\mis cosas\\servidor.py\" --x").unwrap(), "servidor.py");
        assert_eq!(guion("node.exe ./a/b.mjs").unwrap(), "b.mjs");
        assert_eq!(guion("cmd.exe /c dir"), None);
        assert_eq!(guion(""), None);
    }

    #[test]
    fn numeros_reutilizados() {
        // El padre es más nuevo que el hijo: no es su padre de verdad. Y un círculo no cuelga el programa.
        let v = [Nodo { creado: 9, ..n(1, 2, "D:\\a\\a.exe") }, Nodo { creado: 9, ..n(2, 1, "D:\\a\\a.exe") }];
        assert_eq!(agrupar(&v).len(), 2);
        assert_eq!(arbol(1, &[(1, 0, 5), (2, 1, 6), (3, 1, 4), (4, 2, 7)]), [4, 2, 1]);
        assert_eq!(arbol(1, &[(1, 2, 5), (2, 1, 5)]), [2, 1]);
        assert!(arbol(8, &[(1, 0, 5)]).is_empty());
    }
}
