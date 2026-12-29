fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/jaramelocraft.ico");
    println!("cargo:rerun-if-changed=assets");
    require_real_assets();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let icon = std::path::Path::new("assets/jaramelocraft.ico")
        .canonicalize()
        .ok();
    let mut source = String::from("#pragma code_page(65001)\n");
    if let Some(icon) = icon {
        source.push_str(&format!(
            "1 ICON \"{}\"\n",
            icon.display().to_string().replace('\\', "/")
        ));
    } else {
        println!("cargo:warning=Icone personalizado pendente: execute tools/prepare-icon.ps1 com a imagem fornecida.");
    }
    source.push_str(
        r#"
1 VERSIONINFO
FILEVERSION 0,2,3,0
PRODUCTVERSION 0,2,3,0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "CompanyName", "Jaramelocraft\0"
   VALUE "FileDescription", "Jaramelocraft - Beta 0.02.3\0"
   VALUE "FileVersion", "0.02.3 Beta\0"
   VALUE "ProductName", "Jaramelocraft\0"
   VALUE "ProductVersion", "Beta 0.02.3\0"
   VALUE "OriginalFilename", "Jaramelocraft.exe\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#,
    );
    let script = out.join("jaramelocraft.rc");
    std::fs::write(&script, source).unwrap();
    let resource = out.join("jaramelocraft.res");
    let sdk = std::path::Path::new("C:/Program Files (x86)/Windows Kits/10/bin");
    let mut versions: Vec<_> = std::fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .collect();
    versions.sort();
    let compiler = versions.pop().unwrap_or_else(|| "rc.exe".into());
    let result = std::process::Command::new(compiler)
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&script)
        .status();
    if matches!(result, Ok(status) if status.success()) {
        let link_resource = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            let object = out.join("jaramelocraft-resource.o");
            let status = std::process::Command::new("windres")
                .args(["-J", "res", "-O", "coff", "-i"])
                .arg(&resource)
                .arg("-o")
                .arg(&object)
                .status()
                .expect("windres e necessario para o target windows-gnu");
            assert!(status.success(), "windres falhou");
            object
        } else {
            resource
        };
        println!(
            "cargo:rustc-link-arg-bin=Jaramelocraft={}",
            link_resource.display()
        );
    } else {
        panic!("Nao foi possivel compilar os recursos Windows. Instale o Windows SDK (rc.exe).");
    }
}

/// A copy made without Git LFS holds little text files in place of the images
/// and sounds. It would compile, open an empty window and close.
fn require_real_assets() {
    let mut folders = vec![std::path::PathBuf::from("assets")];
    let mut missing = Vec::new();
    while let Some(folder) = folders.pop() {
        for path in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()) {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "png" || e == "ogg" || e == "wav") {
                use std::io::Read;
                let mut start = Vec::new();
                let read = std::fs::File::open(&path).and_then(|f| f.take(23).read_to_end(&mut start));
                if read.is_ok() && start == b"version https://git-lfs" {
                    missing.push(path);
                }
            }
        }
    }
    if let Some(first) = missing.first() {
        panic!(
            "Faltam {} imagens e sons do jogo (por exemplo, {}). Rode na pasta do jogo: git lfs install, depois git lfs pull. Se voce baixou o ZIP do GitHub, ele nao traz esses arquivos: use git clone.",
            missing.len(),
            first.display()
        );
    }
}
