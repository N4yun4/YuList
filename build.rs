use slint_build::{CompilerConfiguration, DefaultTranslationContext};

fn main() {
    println!("cargo:rerun-if-changed=lang");
    // The UI tests find elements through it; the released exe does not carry it.
    let debug_info = std::env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    let config = CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_default_translation_context(DefaultTranslationContext::None)
        .with_bundled_translations("lang")
        .with_debug_info(debug_info);
    slint_build::compile_with_config("ui/main.slint", config).unwrap();

    #[cfg(all(windows, target_env = "msvc"))]
    embed_resources();
}

/// Puts the icon and the version details into the exe.
#[cfg(all(windows, target_env = "msvc"))]
fn embed_resources() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // The version numbers come from Cargo.toml.
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("ProductName", "YuList")
        .set("FileDescription", "YuList")
        .compile()
        .expect("the icon and version details could not be compiled");
}
