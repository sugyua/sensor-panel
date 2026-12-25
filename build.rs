fn main() {
    // So a interface (feature "ui") precisa do build do Tauri;
    // o CLI e os testes do nucleo compilam sem ele.
    #[cfg(feature = "ui")]
    tauri_build::build();
}
