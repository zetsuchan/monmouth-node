use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto_file = "proto/host.proto";
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    tonic_build::configure()
        .build_server(true)
        .build_client(false) // We're the server
        .out_dir(&out_dir)
        .compile(&[proto_file], &["proto"])?;

    println!("cargo:rerun-if-changed={}", proto_file);

    Ok(())
}