//! 按扩展名说明一个文件是什么（2.1 新增），只用于详情文字，不影响类别和清理建议。

use crate::i18n::Text;

/// 一种文件类型：说明和小写扩展名。
type Kind = (Text, &'static [&'static str]);

const KINDS: &[Kind] = &[
    (
        Text::new("图片", "Image"),
        &[
            "avif", "bmp", "cr2", "cr3", "dng", "gif", "heic", "heif", "icns", "ico", "jfif",
            "jpeg", "jpg", "jxl", "nef", "png", "raw", "svg", "tga", "tif", "tiff", "webp",
        ],
    ),
    (
        Text::new("图像工程文件", "Image project"),
        &[
            "ai", "clip", "fig", "kra", "psb", "psd", "sai2", "sketch", "xcf",
        ],
    ),
    (
        Text::new("视频", "Video"),
        &[
            "avi", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts", "mxf", "rmvb",
            "webm", "wmv",
        ],
    ),
    (
        Text::new("音频", "Audio"),
        &[
            "aac", "aiff", "ape", "flac", "m4a", "mid", "midi", "mp3", "ncm", "ogg", "opus", "wav",
            "wma",
        ],
    ),
    (
        Text::new("文档", "Document"),
        &[
            "caj", "doc", "docx", "epub", "key", "md", "mobi", "numbers", "odp", "ods", "odt",
            "pages", "pdf", "ppt", "pptx", "rtf", "tex", "txt", "wps", "xls", "xlsx",
        ],
    ),
    (
        Text::new("压缩包", "Archive"),
        &[
            "7z", "bz2", "gz", "lz4", "rar", "tar", "tbz2", "tgz", "txz", "xz", "zip", "zst",
        ],
    ),
    (
        Text::new("安装包", "Installer or package"),
        &[
            "apk",
            "appimage",
            "appx",
            "appxbundle",
            "cab",
            "crx",
            "deb",
            "dmg",
            "flatpak",
            "ipa",
            "msi",
            "msix",
            "msixbundle",
            "msp",
            "msu",
            "nupkg",
            "pkg",
            "rpm",
            "snap",
            "vsix",
            "whl",
            "xpi",
        ],
    ),
    (
        Text::new("磁盘映像或虚拟机磁盘", "Disk image or virtual disk"),
        &[
            "esd", "img", "iso", "ova", "qcow2", "vdi", "vhd", "vhdx", "vmdk", "wim",
        ],
    ),
    (
        Text::new("程序", "Program"),
        &["app", "bat", "cmd", "com", "exe", "ps1", "scr", "sh"],
    ),
    (
        Text::new("程序库或驱动", "Library or driver"),
        &[
            "a", "dll", "drv", "dylib", "ko", "lib", "node", "ocx", "pyd", "so", "sys",
        ],
    ),
    (
        Text::new("AI 模型权重", "AI model weights"),
        &[
            "ckpt",
            "ggml",
            "gguf",
            "h5",
            "keras",
            "mlmodel",
            "onnx",
            "pt",
            "pth",
            "safetensors",
            "tflite",
        ],
    ),
    (
        Text::new("数据库", "Database"),
        &[
            "accdb", "db", "db3", "duckdb", "ldb", "leveldb", "mdb", "mdf", "realm", "sqlite",
            "sqlite3", "vscdb",
        ],
    ),
    (
        Text::new("数据文件", "Data file"),
        &[
            "arrow", "avro", "bin", "csv", "dat", "feather", "hdf5", "jsonl", "mat", "npy", "npz",
            "parquet", "pickle", "pkl", "tsv",
        ],
    ),
    (
        Text::new("设置或结构化文本", "Settings or structured text"),
        &[
            "cfg",
            "conf",
            "config",
            "ini",
            "json",
            "json5",
            "jsonc",
            "lock",
            "plist",
            "properties",
            "reg",
            "toml",
            "xml",
            "yaml",
            "yml",
        ],
    ),
    (
        Text::new("源代码", "Source code"),
        &[
            "asm", "c", "cc", "cpp", "cs", "css", "dart", "f90", "go", "h", "hpp", "html", "ipynb",
            "java", "jl", "js", "jsx", "kt", "less", "lua", "m", "mjs", "php", "pl", "py", "r",
            "rb", "rs", "scss", "sql", "svelte", "swift", "ts", "tsx", "vue", "zig",
        ],
    ),
    (
        Text::new("编译中间文件", "Build intermediate"),
        &[
            "class",
            "d",
            "ilk",
            "map",
            "o",
            "obj",
            "pdb",
            "pyc",
            "rlib",
            "rmeta",
            "tsbuildinfo",
        ],
    ),
    (
        Text::new("字体", "Font"),
        &["eot", "otf", "ttc", "ttf", "woff", "woff2"],
    ),
    (
        Text::new("游戏或引擎资源", "Game or engine assets"),
        &[
            "assets", "bank", "bsp", "bundle", "pak", "pck", "rpf", "ucas", "uasset", "umap",
            "unity3d", "upk", "utoc", "vpk", "wad", "xp3",
        ],
    ),
    (
        Text::new("三维模型或工程文件", "3D model or CAD file"),
        &[
            "3mf", "blend", "blend1", "c4d", "cae", "catpart", "dae", "dwg", "dxf", "f3d", "fbx",
            "glb", "gltf", "iges", "igs", "ma", "max", "mb", "mph", "odb", "sldasm", "sldprt",
            "step", "stl", "stp", "usd", "usdz",
        ],
    ),
    (
        Text::new("日志或崩溃转储", "Log or crash dump"),
        &["dmp", "etl", "hprof", "log", "mdmp", "stackdump"],
    ),
    (
        Text::new("临时或未完成的文件", "Temporary or incomplete file"),
        &[
            "aria2",
            "crdownload",
            "downloading",
            "opdownload",
            "part",
            "partial",
            "swp",
            "temp",
            "tmp",
        ],
    ),
    (Text::new("备份", "Backup"), &["bak", "old"]),
    (
        Text::new("证书或密钥", "Certificate or key"),
        &[
            "cer", "crt", "gpg", "jks", "kdbx", "keystore", "p12", "pem", "pfx",
        ],
    ),
    (
        Text::new("快捷方式", "Shortcut"),
        &["desktop", "lnk", "url", "webloc"],
    ),
    (Text::new("种子文件", "Torrent"), &["torrent"]),
];

/// 文件类型的说明；没有扩展名或不认识时返回 `None`。
pub fn describe(name: &[u8]) -> Option<&'static Text> {
    let ext = extension(name)?;
    let mut lower = [0; MAX_EXT];
    let lower = &mut lower[..ext.len()];
    lower.copy_from_slice(ext);
    lower.make_ascii_lowercase();
    KINDS
        .iter()
        .find(|(_, exts)| exts.iter().any(|known| known.as_bytes() == lower))
        .map(|(text, _)| text)
}

/// 认得的扩展名都不超过这个长度。
pub(super) const MAX_EXT: usize = 16;

/// 最后一个点之后的部分。以点开头、后面没有别的点的名字（`.bashrc`）没有扩展名。
pub(super) fn extension(name: &[u8]) -> Option<&[u8]> {
    let dot = name.iter().rposition(|&byte| byte == b'.')?;
    let ext = &name[dot + 1..];
    (dot > 0 && !ext.is_empty() && ext.len() <= MAX_EXT).then_some(ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_are_unique_lowercase_and_bilingual() {
        let mut seen = std::collections::HashSet::new();
        for (text, exts) in KINDS {
            assert!(!text.en.is_empty());
            assert!(!text.en.chars().any(|c| ('一'..='鿿').contains(&c)));
            for ext in *exts {
                assert!(
                    ext.len() <= MAX_EXT && *ext == ext.to_ascii_lowercase(),
                    "{ext}"
                );
                assert!(seen.insert(*ext), "重复的扩展名 {ext}");
            }
        }
    }

    #[test]
    fn describes_common_names() {
        let zh = |name: &str| describe(name.as_bytes()).map(|text| text.zh.to_string());
        assert_eq!(zh("IMG_0001.HEIC").as_deref(), Some("图片"));
        assert_eq!(zh("model-q4.gguf").as_deref(), Some("AI 模型权重"));
        assert_eq!(zh("backup.tar.zst").as_deref(), Some("压缩包"));
        for name in [
            "Makefile",
            ".bashrc",
            "trailing.",
            "x.unknown-extension-name",
            "",
        ] {
            assert_eq!(zh(name), None, "{name}");
        }
        assert!(describe(b"\xff\xfe.\xff").is_none());
    }
}
