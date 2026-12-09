fn main() -> Result<(), slint_build::CompileError> {
    let debug_assertions = std::env::var_os("CARGO_CFG_DEBUG_ASSERTIONS").is_some();
    let config = slint_build::CompilerConfiguration::new()
        .with_edition((1, 19))
        .with_debug_info(debug_assertions);
    slint_build::compile_with_config("ui/app.slint", config)
}
