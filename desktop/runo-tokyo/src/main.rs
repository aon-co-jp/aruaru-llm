// runo.tokyo を表示するだけの窓。ページに PC の操作(IPC)は許可しない。
// A window that shows runo.tokyo; the page gets no access to this computer (no IPC capability).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("failed to start");
}
