fn main() {
    println!("cargo::rerun-if-changed=./shaders/glsl/add_images.comp.glsl");
    println!("cargo::rerun-if-changed=./build_glsl.py");
    let from = std::env::var("CARGO_MANIFEST_DIR").unwrap().to_owned();
    let mut to = from.clone() + "\\target";
    println!("cargo:warning=copy {} -> {}", from.clone(), to);

    let mut cmd = "python ".to_owned() + &from.clone() + "\\build_glsl.py " + &from.clone();

    if cfg!(debug_assertions) {
        to += "\\debug";
        cmd += " Debug "
    } else {
        to += "\\release";
        cmd += " Release "
    }

    cmd += &(to.clone());

    println!("cargo:warning={}", cmd.clone());
    let output = std::process::Command::new("cmd")
        .args(&["/C", &cmd])
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);

    for line in stdout.lines() {
        println!("cargo:warning=[python] {}", line);
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!("Python script failed:\n{}", stderr);
    }
}
