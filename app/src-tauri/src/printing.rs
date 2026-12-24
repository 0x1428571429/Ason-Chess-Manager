//! Whether there is a printer at all, so that the print window can offer a
//! PDF instead when there is none.

use std::process::Command;

#[tauri::command(async)]
pub fn has_printer() -> bool {
    let listed = if cfg!(windows) {
        Command::new("powershell").args(["-NoProfile", "-Command", "Get-CimInstance Win32_Printer | Select-Object -ExpandProperty Name"]).output()
    } else {
        Command::new("lpstat").arg("-e").output()
    };
    // Unknown counts as yes: the system's own print dialog will say.
    listed.map_or(true, |out| !String::from_utf8_lossy(&out.stdout).trim().is_empty())
}
