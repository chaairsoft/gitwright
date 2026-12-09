fn main() {
    // The OAuth client id is public, but keeping it out of the repository
    // prevents forks from accidentally reusing the official app.
    println!("cargo:rerun-if-env-changed=GITHUB_CLIENT_ID");
    println!("cargo:rerun-if-changed=github-client-id.txt");

    let id = std::env::var("GITHUB_CLIENT_ID")
        .ok()
        .or_else(|| std::fs::read_to_string("github-client-id.txt").ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if let Some(id) = id {
        println!("cargo:rustc-env=GITHUB_CLIENT_ID={id}");
    }

    tauri_build::build()
}
