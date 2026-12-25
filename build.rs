fn main() {
    println!("cargo:rerun-if-changed=ui/App.tsx");
    println!("cargo:rerun-if-changed=ui/Preview.tsx");
    #[cfg(target_os = "linux")]
    build_linux_ui();
}

#[cfg(target_os = "linux")]
fn build_linux_ui() {
    let sets = [nsh_base::registry_of([
        nsh_base::parts::core as nsh_base::parts::Part,
        nsh_base::parts::fields,
    ])
    .into()];
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for name in ["App", "Preview"] {
        let path = format!("ui/{name}.tsx");
        let source = std::fs::read_to_string(&path).unwrap();
        let code =
            nsh_bundler::compile_module(&path, &source, &sets).expect("compile NSH interface");
        std::fs::write(out.join(format!("{name}.js")), code).unwrap();
    }
    for soname in [
        "libgtk4-layer-shell.so.0",
        "libgtk-4.so.1",
        "libgio-2.0.so.0",
        "libgobject-2.0.so.0",
        "libglib-2.0.so.0",
        "libcairo.so.2",
        "libX11.so.6",
        "libZXing.so.3",
    ] {
        println!("cargo:rustc-link-lib=dylib:+verbatim={soname}");
    }
}
