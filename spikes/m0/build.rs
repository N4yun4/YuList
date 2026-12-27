use slint_build::{CompilerConfiguration, DefaultTranslationContext};

fn main() {
    println!("cargo:rerun-if-changed=lang");
    let config = CompilerConfiguration::new()
        .with_style("fluent".into())
        .with_default_translation_context(DefaultTranslationContext::None)
        .with_bundled_translations("lang");
    slint_build::compile_with_config("ui/main.slint", config).unwrap();
}
