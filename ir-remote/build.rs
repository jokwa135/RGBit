fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("../assets/rgbit.ico")
            .set("ProductName", "RGBit Remote")
            .set("FileDescription", "Sound-card infrared remote")
            .compile()
            .expect("unable to embed remote icon");
    }
    println!("cargo:rerun-if-changed=../assets/rgbit.ico");
}
