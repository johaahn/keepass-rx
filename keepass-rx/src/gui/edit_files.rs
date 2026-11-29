//! Files picked on the edit pages. QML passes a path; Rust reads the file
//! once and keeps the bytes under a token until the entry is saved.

use std::fs;
use std::path::Path;

use cpp::cpp;
use gettextrs::gettext;
use log::warn;
use qmetaobject::{QByteArray, QString, QVariant, QVariantMap};
use secstr::SecStr;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::rx::{
    edit_values_from_map, edit_values_to_map, file_facts, image_data_url, otp_preview,
};

use super::KeepassRx;

const MAX_EDIT_FILE: u64 = 32 * 1024 * 1024;
const ICON_SIZE: i32 = 128;

cpp! {{
    #include <QtCore/QBuffer>
    #include <QtCore/QByteArray>
    #include <QtGui/QImage>
}}

/// Decodes an image with Qt, scales it down to fit 128 by 128 pixels and
/// encodes it as PNG.
fn scale_icon(data: &[u8]) -> Option<Vec<u8>> {
    let input = QByteArray::from(data);
    let mut output = QByteArray::default();
    let input = &input;
    let output_ref = &mut output;
    let size = ICON_SIZE;
    let ok = unsafe {
        cpp!([input as "const QByteArray *", output_ref as "QByteArray *", size as "int"] -> bool as "bool" {
            QImage image;
            if (!image.loadFromData(*input) || image.isNull()) {
                return false;
            }
            if (image.width() > size || image.height() > size) {
                image = image.scaled(size, size, Qt::KeepAspectRatio, Qt::SmoothTransformation);
            }
            QBuffer buffer(output_ref);
            buffer.open(QIODevice::WriteOnly);
            return image.save(&buffer, "PNG");
        })
    };
    ok.then(|| output.to_slice().to_vec())
}

fn read_file(path: &Path) -> Result<Zeroizing<Vec<u8>>, String> {
    let size = fs::metadata(path).map_err(|err| err.to_string())?.len();
    if size > MAX_EDIT_FILE {
        return Err(gettext("Files over 32 MiB cannot be added"));
    }
    fs::read(path).map(Zeroizing::new).map_err(|err| err.to_string())
}

fn result(pairs: &[(&str, QVariant)]) -> QVariantMap {
    let mut map = QVariantMap::default();
    for (key, value) in pairs {
        map.insert((*key).into(), value.clone());
    }
    map
}

fn failure(message: String) -> QVariantMap {
    result(&[
        ("ok", false.into()),
        ("error", QString::from(message).into()),
    ])
}

impl KeepassRx {
    pub(super) fn import_edit_file(&self, path: QString, purpose: QString) -> QVariantMap {
        let path = path.to_string();
        let path = Path::new(path.strip_prefix("file://").unwrap_or(&path));
        let read = read_file(path);

        #[cfg(not(feature = "sailfish"))]
        if let Err(err) = fs::remove_file(path) {
            warn!("Could not remove the imported file: {err}");
        }

        let data = match read {
            Ok(data) => data,
            Err(message) => return failure(message),
        };
        let data = match purpose.to_string().as_str() {
            "icon" => match scale_icon(&data) {
                Some(png) => Zeroizing::new(png),
                None => return failure(gettext("This file is not an image the app can read")),
            },
            _ => data,
        };
        let (size, mime) = file_facts(&data);
        let data_url = match purpose.to_string().as_str() {
            "icon" => image_data_url(&data).unwrap_or_default(),
            _ => String::new(),
        };
        let token = Uuid::new_v4().to_string();
        self.edit_files
            .borrow_mut()
            .insert(token.clone(), SecStr::new(data.to_vec()));
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        result(&[
            ("ok", true.into()),
            ("token", QString::from(token).into()),
            ("name", QString::from(name).into()),
            ("size", QString::from(size.to_string()).into()),
            ("mimeType", QString::from(mime).into()),
            ("dataUrl", QString::from(data_url).into()),
        ])
    }

    pub(super) fn clear_edit_files(&self) {
        self.edit_files.borrow_mut().clear();
    }
}

pub(super) fn preview_otp(values: QVariantMap) -> QVariantMap {
    edit_values_to_map(&otp_preview(&edit_values_from_map(values)))
}
