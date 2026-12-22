// Se ejecuta antes de compilar la app: convierte las pantallas .slint en código Rust.
fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/main.slint", config)
        .expect("no se pudo compilar ui/main.slint");
}
