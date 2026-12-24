//! Compartilhamento de temas: um arquivo `.kalkan` é um zip com o `theme.toml`
//! e as mídias da pasta do tema.

use kalkan_rs::renderer::engine::ThemeFile;
use serde_json::Value;
use std::io::{Read, Write};
use std::path::Path;

/// Extensões aceitas dentro do pacote (nada executável entra na pasta de temas).
pub const MEDIA: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "apng", "mp4", "m4v", "mov", "wmv", "avi", "mkv", "ttf", "otf",
];
/// Tamanho máximo do conteúdo descompactado.
const MAX_BYTES: u64 = 300 << 20;

pub fn is_media(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| MEDIA.contains(&e.to_ascii_lowercase().as_str()))
}

pub fn export(dir: &Path, out: &Path) -> anyhow::Result<()> {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(out)?);
    let opt = zip::write::SimpleFileOptions::default();
    for e in std::fs::read_dir(dir)?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if e.path().is_file() && (name == "theme.toml" || is_media(&name)) {
            zip.start_file(name, opt)?;
            std::io::copy(&mut std::fs::File::open(e.path())?, &mut zip)?;
        }
    }
    zip.finish()?.flush()?;
    Ok(())
}

/// Caminhos de um tema recebido de terceiros só podem apontar para a própria
/// pasta: um caminho de rede faria o Windows se autenticar num servidor alheio.
fn check_paths(v: &Value) -> anyhow::Result<()> {
    match v {
        Value::Object(m) => {
            for (k, v) in m {
                if let (true, Some(s)) = (k == "path" || k == "font", v.as_str()) {
                    anyhow::ensure!(!s.contains([':', '\\', '/']) && s != "..", "o tema aponta para fora da própria pasta: {s}");
                }
                check_paths(v)?;
            }
        }
        Value::Array(a) => a.iter().try_for_each(check_paths)?,
        _ => {}
    }
    Ok(())
}

/// Extrai o pacote em `dir` (pasta nova) e devolve o tema lido.
pub fn import(file: &Path, dir: &Path) -> anyhow::Result<ThemeFile> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(file)?)
        .map_err(|_| anyhow::anyhow!("este arquivo não é um tema do Kalkan Studio"))?;
    let mut theme = None;
    let mut left = MAX_BYTES;
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        // Só o nome do arquivo interessa: descarta qualquer pasta do pacote.
        let Some(name) = entry.name()?.rsplit(['/', '\\']).next().map(str::to_string) else { continue };
        if entry.is_dir() || entry.is_symlink() || name.contains(':') || !(name == "theme.toml" || is_media(&name)) {
            continue;
        }
        let mut data = Vec::new();
        entry.take(left + 1).read_to_end(&mut data)?;
        left = left.checked_sub(data.len() as u64).ok_or_else(|| anyhow::anyhow!("o tema é grande demais"))?;
        if name == "theme.toml" {
            let t: ThemeFile = toml::from_str(std::str::from_utf8(&data)?)?;
            check_paths(&serde_json::to_value(&t)?)?;
            theme = Some(t);
        }
        std::fs::write(dir.join(name), data)?;
    }
    theme.ok_or_else(|| anyhow::anyhow!("o arquivo não contém um theme.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("kalkan-share-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn pack(out: &Path, files: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(out).unwrap());
        for (n, c) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(c.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    /// Temas exportados pela 0.7.0 (biblioteca zip 2.6.1) continuam abrindo.
    #[test]
    fn opens_packages_from_0_7_0() {
        let d = tmp("v070");
        let z = d.join("t.kalkan");
        std::fs::write(&z, include_bytes!("testdata/tema-0.7.0.kalkan")).unwrap();
        assert_eq!(import(&z, &d).unwrap().meta.name, "Tema da 0.7.0");
        assert_eq!(std::fs::read(d.join("bg.png")).unwrap(), [7u8; 4096]);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn roundtrip_and_hostile_packages() {
        let (a, b, c) = (tmp("a"), tmp("b"), tmp("c"));
        std::fs::write(a.join("theme.toml"), "[meta]\nname = \"Oi\"\n").unwrap();
        std::fs::write(a.join("bg.png"), "x").unwrap();
        std::fs::write(a.join("theme.toml.bak"), "x").unwrap();
        let z = c.join("t.kalkan");
        export(&a, &z).unwrap();
        assert_eq!(import(&z, &b).unwrap().meta.name, "Oi");
        assert!(b.join("bg.png").is_file() && !b.join("theme.toml.bak").exists());

        // Travessia de pasta e executáveis são ignorados.
        pack(&z, &[("../../fora.png", "x"), ("mau.exe", "x"), ("pasta/theme.toml", "")]);
        import(&z, &b).unwrap();
        assert!(b.join("fora.png").is_file() && !b.join("mau.exe").exists());
        assert!(!b.parent().unwrap().parent().unwrap().join("fora.png").exists());

        // Atalhos (links simbólicos) também.
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        let opt = zip::write::SimpleFileOptions::default();
        w.start_file("theme.toml", opt).unwrap();
        w.add_symlink("atalho.png", "../../segredo.png", opt).unwrap();
        w.finish().unwrap();
        import(&z, &b).unwrap();
        assert!(std::fs::symlink_metadata(b.join("atalho.png")).is_err());

        pack(&z, &[("theme.toml", "[background]\ntype = \"static\"\npath = '\\\\servidor\\x.png'\n")]);
        assert!(import(&z, &b).is_err(), "caminho de rede é recusado");
        pack(&z, &[("a.png", "x")]);
        assert!(import(&z, &b).is_err());
        for d in [a, b, c] {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
