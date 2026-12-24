// SPDX-License-Identifier: AGPL-3.0-only
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let proto = "../../spec/proto/plaza.proto";
    println!("cargo:rerun-if-changed={proto}");
    let fds = protox::compile([proto], ["../../spec/proto"])?;
    prost_build::Config::new().compile_fds(fds)?;
    Ok(())
}
