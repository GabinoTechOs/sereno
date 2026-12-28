//! Escribe las lecturas en un archivo, una por línea, sin nombres de programas. Lo usa `pruebas/comparar.ps1`.

use std::io::Write;
use std::time::{Duration, Instant, SystemTime};

pub fn volcar(archivo: &str, segundos: u64) {
    let Ok(mut f) = std::fs::File::create(archivo) else { return };
    let m = crate::muestreo::Muestreo::arrancar(1000, false, || {});
    let (t, mut antes) = (Instant::now(), 0);
    while t.elapsed() < Duration::from_secs(segundos) {
        std::thread::sleep(Duration::from_millis(50));
        let x = m.foto();
        if x.numero == antes {
            continue;
        }
        antes = x.numero;
        let hora = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs_f64();
        let procesos: Vec<_> = x.procesos.iter().map(|p| serde_json::json!([p.pid, p.uso.cpu, p.uso.memoria, p.uso.disco, p.uso.red, p.uso.gpu])).collect();
        let j = serde_json::json!({
            "hora": hora, "cpu": x.cpu, "mhz": x.mhz, "grados": x.grados.and_then(|g| g.ok()), "usada": x.memoria.usada(), "comprometida": x.memoria.comprometida,
            "discos": x.discos.iter().map(|d| serde_json::json!([d.numero, d.activo, d.lee, d.escribe, d.grados])).collect::<Vec<_>>(),
            "red": x.tarjetas.iter().map(|t| [t.baja, t.sube]).collect::<Vec<_>>(),
            "gpu": x.graficas.iter().map(|g| serde_json::json!([g.uso, g.memoria, g.grados, g.mhz, g.gasto])).collect::<Vec<_>>(),
            "coste_ms": x.coste.as_secs_f64() * 1000.0, "procesos": procesos,
        });
        let _ = writeln!(f, "{j}");
    }
}
