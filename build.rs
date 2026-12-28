fn main() -> Result<(), String> {
    println!("cargo:rerun-if-changed=installer/garage.ico");
    println!("cargo:rerun-if-changed=installer/garage.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for(
            "installer/garage.rc",
            ["dualzone-garage"],
            [
                concat!("DZ_MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")),
                concat!("DZ_MINOR=", env!("CARGO_PKG_VERSION_MINOR")),
                concat!("DZ_PATCH=", env!("CARGO_PKG_VERSION_PATCH")),
            ],
        )
        .manifest_required()
        .map_err(|error| format!("Failed to embed Windows resources: {error:?}"))?;
    }
    Ok(())
}
