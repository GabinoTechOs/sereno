//! Programas que vienen con Windows y se pueden quitar. Solo los de esta lista, solo para este usuario y de uno en uno.

use serde::{Deserialize, Serialize};
use windows::ApplicationModel::Package;
use windows::Management::Deployment::PackageManager;
use windows::core::HSTRING;

use crate::acciones::Fallo;
use crate::idiomas::{tr, trf};

/// Nada de lo que Windows u otros programas necesitan: ni la Tienda, ni los códecs, ni las piezas de Xbox.
const SABIDOS: &[&str] = &[
    "7EE7776C.LinkedInforWindows",
    "Clipchamp.Clipchamp",
    "Microsoft.3DBuilder",
    "Microsoft.BingNews",
    "Microsoft.BingWeather",
    "Microsoft.Copilot",
    "Microsoft.GetHelp",
    "Microsoft.Getstarted",
    "Microsoft.Microsoft3DViewer",
    "Microsoft.MicrosoftOfficeHub",
    "Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.MicrosoftStickyNotes",
    "Microsoft.MixedReality.Portal",
    "Microsoft.OutlookForWindows",
    "Microsoft.PowerAutomateDesktop",
    "Microsoft.SkypeApp",
    "Microsoft.Todos",
    "Microsoft.WindowsAlarms",
    "Microsoft.WindowsFeedbackHub",
    "Microsoft.WindowsMaps",
    "Microsoft.WindowsSoundRecorder",
    "Microsoft.YourPhone",
    "Microsoft.ZuneMusic",
    "Microsoft.ZuneVideo",
    "MicrosoftCorporationII.QuickAssist",
    "MSTeams",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Traido {
    pub nombre: String,
    /// Con esto se encuentra en la Tienda.
    pub familia: String,
    /// Clave de su icono.
    pub ficha: String,
    /// Lo quitó este programa.
    #[serde(skip)]
    pub quitado: bool,
}

fn mal(e: windows::core::Error) -> Fallo {
    if e.code().0 as u32 == 0x8007_0005 { Fallo::Otro(tr("Quien administra este equipo no deja cambiarlo.").into()) } else { Fallo::Otro(e.message()) }
}

fn libreta() -> std::path::PathBuf {
    crate::ajustes::carpeta().join("quitados.json")
}

fn quitados() -> Vec<Traido> {
    std::fs::read(libreta()).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
}

fn mirar(p: &Package) -> Option<Traido> {
    let id = p.Id().ok()?;
    if !SABIDOS.contains(&id.Name().ok()?.to_string().as_str()) {
        return None;
    }
    let app = p.GetAppListEntries().ok().and_then(|v| v.GetAt(0).ok()).and_then(|a| a.AppUserModelId().ok());
    Some(Traido { nombre: p.DisplayName().ok()?.to_string(), familia: id.FamilyName().ok()?.to_string(), ficha: app.map_or(String::new(), |a| format!("app:{a}")), quitado: false })
}

/// Los que hay y, detrás, los que quitó este programa y siguen sin estar.
pub fn lista() -> Vec<Traido> {
    let mut v: Vec<Traido> = PackageManager::new().and_then(|m| m.FindPackagesByUserSecurityId(&HSTRING::new())).map(|v| v.into_iter().filter_map(|p| mirar(&p)).collect()).unwrap_or_default();
    v.sort_by_cached_key(|t| crate::formato::llano(&t.nombre));
    let fuera: Vec<Traido> = quitados().into_iter().filter(|q| v.iter().all(|t| t.familia != q.familia)).map(|q| Traido { quitado: true, ..q }).collect();
    v.extend(fuera);
    v
}

pub fn quitar(t: &Traido) -> Result<(), Fallo> {
    let m = PackageManager::new().map_err(mal)?;
    // Se vuelve a buscar: así solo se puede quitar algo de la lista.
    let p = m.FindPackagesByUserSecurityIdPackageFamilyName(&HSTRING::new(), &HSTRING::from(&t.familia)).map_err(mal)?.into_iter().find(|p| mirar(p).is_some()).ok_or_else(|| Fallo::Otro(tr("Ese programa ya no está.").into()))?;
    let completo = p.Id().and_then(|i| i.FullName()).map_err(mal)?;
    let r = m.RemovePackageAsync(&completo).and_then(|o| o.join()).map_err(mal)?;
    r.ExtendedErrorCode().and_then(|c| c.ok()).map_err(mal)?;
    let mut v = quitados();
    v.retain(|q| q.familia != t.familia);
    v.push(t.clone());
    std::fs::write(libreta(), serde_json::to_string_pretty(&v).unwrap()).map_err(|e| Fallo::Otro(trf("Quitado, pero no se pudo apuntar: {}", &[&e])))
}

/// Abre su página en la Tienda; instalarlo lo decide la persona.
pub fn volver(t: &Traido) -> Result<(), Fallo> {
    crate::acciones::ejecutar(&format!("ms-windows-store://pdp/?PFN={}", t.familia), "", "open")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Solo mira: en las pruebas no se quita nada de verdad.
    #[test]
    fn solo_los_de_la_lista() {
        for t in lista() {
            println!("{t:?}");
            assert!(SABIDOS.iter().any(|s| t.familia.starts_with(&format!("{s}_"))));
            assert!(!t.nombre.is_empty() && !t.nombre.starts_with("ms-resource"));
        }
        for f in ["Microsoft.WindowsStore_8wekyb3d8bbwe", "Microsoft.NoExiste_8wekyb3d8bbwe"] {
            assert!(quitar(&Traido { nombre: "x".into(), familia: f.into(), ficha: String::new(), quitado: false }).is_err());
        }
    }
}
