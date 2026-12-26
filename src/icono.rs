// El icono: el farol del sereno, encendido. Lo usan la ventana y, al compilar, el .exe.

/// Piezas del farol en una caja de -1 a 1, con la y hacia abajo. Las mismas que dibuja la ventana.
pub const CAPERUZA: [(f32, f32); 4] = [(-0.20, -0.64), (0.20, -0.64), (0.56, -0.36), (-0.56, -0.36)];
pub const CRISTAL: [(f32, f32); 4] = [(-0.50, -0.33), (0.50, -0.33), (0.38, 0.58), (-0.38, 0.58)];
pub const BASE: [(f32, f32); 4] = [(-0.46, 0.62), (0.46, 0.62), (0.46, 0.76), (-0.46, 0.76)];
/// Centro del ojo derecho y la mitad de su ancho y su alto.
pub const OJO: (f32, f32, f32, f32) = (0.18, 0.08, 0.075, 0.145);

const NOCHE: [f32; 3] = [22.0, 34.0, 56.0];
const METAL: [f32; 3] = [226.0, 233.0, 244.0];
const LUZ: [f32; 3] = [255.0, 213.0, 107.0];

/// Imagen cuadrada en RGBA.
pub fn icono(tam: usize) -> Vec<u8> {
    const M: usize = 6;
    // Distancia al borde de un rectángulo redondeado con centro (cx, cy).
    let caja = |x: f32, y: f32, cx: f32, cy: f32, an: f32, al: f32, r: f32| ((x - cx).abs() - an + r).max(0.0).hypot(((y - cy).abs() - al + r).max(0.0)) - r;
    // Dentro de una pieza convexa, con un poco de grosor alrededor.
    let pieza = |t: &[(f32, f32)], x: f32, y: f32| (0..t.len()).all(|i| {
        let (a, b) = (t[i], t[(i + 1) % t.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        dx * (y - a.1) - dy * (x - a.0) > -0.03 * dx.hypot(dy)
    });
    let mut salida = Vec::with_capacity(tam * tam * 4);
    for y in 0..tam {
        for x in 0..tam {
            let mut suma = [0f32; 4];
            for k in 0..M * M {
                let u = (x as f32 + ((k % M) as f32 + 0.5) / M as f32) / tam as f32 * 2.0 - 1.0;
                let v = (y as f32 + ((k / M) as f32 + 0.5) / M as f32) / tam as f32 * 2.0 - 1.0;
                if caja(u, v, 0.0, 0.0, 0.96, 0.96, 0.44) > 0.0 {
                    continue;
                }
                // El farol ocupa casi todo el cuadro para que se reconozca también en pequeño.
                let (a, b) = (u / 0.88, v / 0.88);
                let brillo = (1.0 - a.hypot(b - 0.12) / 1.15).clamp(0.0, 1.0) * 0.42;
                let mut c = [0, 1, 2].map(|i| NOCHE[i] + (LUZ[i] - NOCHE[i]) * brillo);
                if pieza(&CRISTAL, a, b) {
                    c = LUZ;
                }
                if pieza(&CAPERUZA, a, b) || pieza(&BASE, a, b) || (a.hypot(b + 0.79) - 0.12).abs() < 0.045 {
                    c = METAL;
                }
                if caja(a.abs(), b, OJO.0, OJO.1, OJO.2 * 1.15, OJO.3 * 1.15, OJO.2 * 1.15) < 0.0 {
                    c = NOCHE;
                }
                (0..3).for_each(|i| suma[i] += c[i]);
                suma[3] += 1.0;
            }
            let n = suma[3].max(1.0);
            salida.extend([suma[0] / n, suma[1] / n, suma[2] / n, suma[3] * 255.0 / (M * M) as f32].map(|x| x.round() as u8));
        }
    }
    salida
}

// Solo al compilar.
#[allow(dead_code)]
/// El mismo icono en el formato de Windows: cabecera, color de abajo arriba y máscara.
pub fn imagen(tam: usize) -> Vec<u8> {
    let mut v = 40u32.to_le_bytes().to_vec();
    v.extend((tam as u32).to_le_bytes());
    v.extend((tam as u32 * 2).to_le_bytes());
    v.extend([1, 0, 32, 0]);
    v.extend([0; 24]);
    for fila in icono(tam).chunks(tam * 4).rev() {
        v.extend(fila.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    v.resize(v.len() + tam.div_ceil(32) * 4 * tam, 0);
    v
}
