use std::env;

fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_RVC_CPU");
    if env::var_os("CARGO_FEATURE_RVC_CPU").is_none() {
        return;
    }

    match env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("linux") => {
            // The release packager places libdnnl.so beside this executable.
            // Keep the install independent of a build-machine SDK path.
            println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN");
        }
        Ok("macos") => {
            // The release packager places libdnnl.dylib beside this executable.
            println!("cargo:rustc-link-arg=-Wl,-rpath,@loader_path");
        }
        Ok("windows") => {
            // Windows searches the executable directory for dnnl.dll.
        }
        _ => {}
    }
}
