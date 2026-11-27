//! The vendor device name. The allocator asks for it before the first
//! allocation, so nothing here allocates.

use std::fs::File;
use std::io::Read;

const BUILD_PROPS: &str = "/vendor/build.prop";
const PROPERTY_AREA: &str = "/dev/__properties__/u:object_r:build_vendor_prop:s0";
const LINE_KEY: &[u8] = b"ro.product.vendor.device=";
const AREA_KEY: &[u8] = b"ro.product.vendor.device\0";
const FILE_MAX: usize = 128 * 1024;
const VALUE_MAX: usize = 92;

#[derive(Clone, Copy, Debug)]
pub struct DeviceName {
    bytes: [u8; VALUE_MAX],
    len: usize,
}

impl DeviceName {
    fn new(value: &[u8]) -> Option<Self> {
        let value = value.trim_ascii();
        let mut bytes = [0; VALUE_MAX];
        bytes.get_mut(..value.len())?.copy_from_slice(value);
        let len = value.len();
        (len > 0).then_some(Self { bytes, len })
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

pub fn device_name() -> Option<DeviceName> {
    read_name(BUILD_PROPS, name_in_lines).or_else(|| read_name(PROPERTY_AREA, name_in_area))
}

fn read_name(path: &str, find: fn(&[u8]) -> Option<DeviceName>) -> Option<DeviceName> {
    let mut content = [0; FILE_MAX];
    let len = File::open(path).ok()?.read(&mut content).ok()?;
    find(&content[..len])
}

fn name_in_lines(content: &[u8]) -> Option<DeviceName> {
    let mut lines = content.split(|byte| *byte == b'\n');
    lines.find_map(|line| DeviceName::new(line.strip_prefix(LINE_KEY)?))
}

/// The property area has the value in a fixed field right before the key.
fn name_in_area(content: &[u8]) -> Option<DeviceName> {
    let key = content
        .windows(AREA_KEY.len())
        .position(|window| window == AREA_KEY)?;
    let field = &content[key.checked_sub(VALUE_MAX)?..key];
    DeviceName::new(field.split(|byte| *byte == 0).next()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(name: Option<DeviceName>) -> Option<String> {
        name.map(|name| String::from_utf8(name.as_bytes().to_vec()).unwrap())
    }

    #[test]
    fn the_name_is_on_its_own_line() {
        let name = |content: &str| text(name_in_lines(content.as_bytes()));
        let content = "ro.a=b\nro.product.vendor.device=JP2601\nro.c=d\n";
        assert_eq!(name(content).unwrap(), "JP2601");
        assert!(name("ro.product.vendor.model=JP2601\n").is_none());
        assert!(name("x.ro.product.vendor.device=JP2601\n").is_none());
        assert!(name("ro.product.vendor.device=\n").is_none());
    }

    #[test]
    fn the_name_is_before_its_key() {
        let mut area = [0; 400];
        let key = 200;
        area[key..key + AREA_KEY.len()].copy_from_slice(AREA_KEY);
        assert!(name_in_area(&area).is_none());
        area[key - VALUE_MAX..][..5].copy_from_slice(b"algiz");
        assert_eq!(text(name_in_area(&area)).unwrap(), "algiz");
        assert!(name_in_area(&area[key - 10..]).is_none());
        assert!(name_in_area(&area[..key]).is_none());
    }

    #[test]
    fn a_missing_file_has_no_name() {
        assert!(read_name("/proc/self/no-such-file", name_in_lines).is_none());
    }
}
