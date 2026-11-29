use base64::{Engine, prelude::BASE64_STANDARD};
use infer;
use uuid::Uuid;

mod kpxc {
    include!(concat!(env!("OUT_DIR"), "/kpxc_icons.rs"));
}

pub fn builtin_icon_count() -> usize {
    kpxc::FILES.len()
}

pub fn builtin_icon_files() -> impl Iterator<Item = &'static str> {
    kpxc::FILES.iter().copied()
}

/// A `data:` URL for an image, when its type is known.
pub fn image_data_url(data: &[u8]) -> Option<String> {
    infer::get(data).map(|kind| {
        format!(
            "data:{};base64,{}",
            kind.mime_type(),
            BASE64_STANDARD.encode(data)
        )
    })
}

pub fn to_builtin_icon(icon_id: usize) -> Option<String> {
    if icon_id < kpxc::FILES.len() {
        Some(kpxc::FILES[icon_id].to_string())
    } else {
        None
    }
}

#[derive(Default, Clone, Debug, Hash, Eq, PartialEq)]
pub enum RxIcon {
    Builtin(usize),
    Image { uuid: Uuid, data: Vec<u8> },
    #[default]
    None,
}

impl RxIcon {
    pub fn is_builtin(&self) -> bool {
        matches!(self, Self::Builtin(_))
    }

    pub fn icon_path(&self) -> Option<String> {
        if matches!(self, Self::None) {
            return None;
        }

        match self {
            RxIcon::None => None,
            RxIcon::Builtin(id) => to_builtin_icon(*id),
            RxIcon::Image { data, .. } => image_data_url(data),
        }
    }
}
