fn main() -> Result<(), String> {
    println!("cargo:rerun-if-changed=installer/garage.ico");
    println!("cargo:rerun-if-changed=installer/garage.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile_for(
            "installer/garage.rc",
            ["dualzone-garage"],
            embed_resource::NONE,
        )
        .manifest_required()
        .map_err(|error| format!("Failed to embed Windows icon: {error:?}"))?;
    }
    Ok(())
}
