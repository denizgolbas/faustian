//! Compiles shim/wpe_shim.c against the system's WPE WebKit when pkg-config finds it, and sets
//! `cfg(has_wpe)`. Without WPE (macOS, Windows, Ubuntu's archive has no WPE packages) nothing is
//! compiled and the binary is a stub. `FAUSTIAN_REQUIRE_WPE=1` turns a missing WPE into a build
//! error, so the probe's own CI cannot silently build the stub.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_wpe)");
    println!("cargo::rerun-if-changed=shim/wpe_shim.c");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=FAUSTIAN_REQUIRE_WPE");
    let require = std::env::var("FAUSTIAN_REQUIRE_WPE").is_ok_and(|v| v == "1");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        assert!(
            !require,
            "FAUSTIAN_REQUIRE_WPE=1 but the target is not Linux"
        );
        return;
    }
    let mut cfg = pkg_config::Config::new();
    cfg.cargo_metadata(false);
    let libs = [
        "wpe-webkit-2.0",
        "wpebackend-fdo-1.0",
        "wpe-1.0",
        "wayland-server",
        "egl",
    ]
    .iter()
    .map(|name| cfg.probe(name))
    .collect::<Result<Vec<_>, _>>();
    let libs = match libs {
        Ok(libs) => libs,
        Err(e) => {
            assert!(
                !require,
                "FAUSTIAN_REQUIRE_WPE=1 but WPE was not found: {e}"
            );
            println!("cargo::warning=WPE WebKit not found, building the stub: {e}");
            return;
        }
    };
    let mut build = cc::Build::new();
    build
        .file("shim/wpe_shim.c")
        .warnings(true)
        .extra_warnings(true);
    for lib in &libs {
        build.includes(&lib.include_paths);
        for (k, v) in &lib.defines {
            build.define(k, v.as_deref());
        }
    }
    build.compile("wpe_shim");
    for lib in &libs {
        for path in &lib.link_paths {
            println!("cargo::rustc-link-search=native={}", path.display());
        }
        for name in &lib.libs {
            println!("cargo::rustc-link-lib=dylib={name}");
        }
    }
    println!("cargo::rustc-cfg=has_wpe");
}
