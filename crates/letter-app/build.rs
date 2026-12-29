//! Gives the programs for Windows their icon and their version.

fn main() -> anyhow::Result<()> {
    println!("cargo:rerun-if-changed=windows");
    if std::env::var("CARGO_CFG_TARGET_OS")? == "windows" {
        winresource::WindowsResource::new()
            // GPUI looks for the icon of its windows under the number 1.
            .set_icon_with_id("windows/letter.ico", "1")
            .set("ProductName", "Letter")
            .set("FileDescription", "Letter")
            .compile()?;
    }
    Ok(())
}
