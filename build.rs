use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn run_cmd(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".into())
}

fn main() {
    // Expose Git commit, build date, rustc version, and target triple for the professional About page
    let commit = run_cmd("git", &["rev-parse", "--short", "HEAD"]);
    let build_date = run_cmd("date", &["-u", "+%Y-%m-%d"]);
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    let rustc_ver = run_cmd(&rustc, &["--version"])
        .split(" (")
        .next()
        .unwrap_or("rustc")
        .to_owned();
    let target = env::var("TARGET").unwrap_or_default();

    println!("cargo:rustc-env=DL_COMMIT={commit}");
    println!("cargo:rustc-env=DL_BUILD_DATE={build_date}");
    println!("cargo:rustc-env=DL_RUSTC={rustc_ver}");
    println!("cargo:rustc-env=DL_TARGET={target}");
    println!("cargo:rerun-if-changed=.git/HEAD");

    let ver_clean = rustc_ver.trim_start_matches("rustc ").trim().to_owned();
    if !ver_clean.is_empty() {
        println!("cargo:rustc-env=RUSTC_VERSION={ver_clean}");
    }
    println!("cargo:rerun-if-changed=build.rs");

    let icon_dir = PathBuf::from("assets/file-icons");
    println!("cargo:rerun-if-changed={}", icon_dir.display());

    let mut icons = fs::read_dir(&icon_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let extension = path.extension()?.to_str()?.to_ascii_lowercase();
            let priority = match extension.as_str() {
                "svg" => 0,
                "png" => 1,
                "ico" => 2,
                _ => return None,
            };
            let file_type = path.file_stem()?.to_str()?.to_ascii_lowercase();
            if file_type.is_empty() {
                return None;
            }
            println!("cargo:rerun-if-changed={}", path.display());
            Some((file_type, extension, priority, path))
        })
        .collect::<Vec<_>>();
    icons.sort_by(|a, b| (&a.0, a.2, &a.3).cmp(&(&b.0, b.2, &b.3)));

    let mut generated = String::from("pub static CUSTOM_FILE_ICONS: &[(&str, &str, &[u8])] = &[\n");
    for (file_type, format, _, path) in icons {
        let absolute_path = env::current_dir()
            .expect("project directory is available")
            .join(path);
        generated.push_str(&format!(
            "    ({file_type:?}, {format:?}, include_bytes!({absolute_path:?})),\n"
        ));
    }
    generated.push_str("];\n");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set"));
    fs::write(out_dir.join("file_icons.rs"), generated)
        .expect("generated file icon map can be written");
}
