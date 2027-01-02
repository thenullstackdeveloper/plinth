//! A template with its moving pictures stopped, for the tests that open it hundreds of times.
//!
//! A panel reads the first frame of each animated picture, writes it as a PNG and puts both in
//! `data:` URIs every time a template opens. That is once for whoever uses Plinth, and here once a
//! press. What a button says and sends has nothing to do with its picture.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use plinth_domain::{ImageKind, ImageOrigin, Template};
use plinth_infra::template_dir::{TemplateAssets, TemplatePackage};

/// A template to open, and the folder of its pictures if some of them moved. The folder goes with it.
pub struct Stilled {
    pub package: TemplatePackage,
    folder: Option<PathBuf>,
}

impl Drop for Stilled {
    fn drop(&mut self) {
        if let Some(folder) = &self.folder {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

/// `package`, which loads as `template`, with a still picture of the same size in place of each
/// animated WebP. The rest of its files are the same, and a template without any is left as it is.
pub fn stilled(package: &TemplatePackage, template: &Template) -> Stilled {
    static FOLDERS: AtomicU32 = AtomicU32::new(0);
    let moves = |kind: ImageKind, animated: bool| animated && kind == ImageKind::Webp;
    if !template
        .images()
        .iter()
        .any(|image| moves(image.kind, image.animated))
    {
        return Stilled {
            package: package.clone(),
            folder: None,
        };
    }
    let folder = std::env::temp_dir().join(format!(
        "plinth-stilled-{}-{}",
        std::process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));
    for image in template.images() {
        let ImageOrigin::File(path) = &image.origin else {
            continue;
        };
        let mut file = folder.clone();
        file.extend(path.parts());
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        if moves(image.kind, image.animated) {
            std::fs::write(file, still_webp(image.width, image.height)).unwrap();
        } else {
            std::fs::write(file, &image.bytes).unwrap();
        }
    }
    // What it changes of its widgets is in files of its folder too, and not in those it loads as.
    if let TemplateAssets::Folder(own) = &package.assets {
        for name in template.widgets().keys() {
            let file = format!("widgets/{}/widget.yaml", name.as_str());
            let there = folder.join(&file);
            std::fs::create_dir_all(there.parent().unwrap()).unwrap();
            std::fs::copy(own.join(&file), there).unwrap();
        }
    }
    Stilled {
        package: TemplatePackage {
            yaml: package.yaml.clone(),
            assets: TemplateAssets::Folder(folder.clone()),
        },
        folder: Some(folder),
    }
}

/// The header of a still WebP of `width` × `height`, which is all that is read of one.
fn still_webp(width: u32, height: u32) -> Vec<u8> {
    let size = (width - 1) | (height - 1) << 14;
    let mut data = vec![0x2f];
    data.extend(size.to_le_bytes());
    let mut file = b"RIFF".to_vec();
    file.extend(18u32.to_le_bytes());
    file.extend(b"WEBPVP8L");
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(data);
    // A chunk of odd length is followed by one byte of padding.
    file.push(0);
    file
}
