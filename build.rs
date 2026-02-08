fn main() {
    // Tell the macOS linker “the executable directory itself is an rpath”.
    #[cfg(target_os = "macos")]
    println!("cargo:rustc-link-arg=-Wl,-rpath,@loader_path");
}