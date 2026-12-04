//! Windows 上用已安装的 WIC 解码器读 WebP，不引入新的 crate。
//! 非 Windows 或本机没有 WebP 解码器时返回 `None`。调用方跳过该图，不因此整页失败。

pub(crate) fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && bytes.starts_with(b"RIFF") && bytes[8..12] == *b"WEBP"
}

pub(crate) fn is_emf(bytes: &[u8]) -> bool {
    if bytes.len() < 44 {
        return false;
    }
    u32_le(bytes, 0) == Some(1) && u32_le(bytes, 40) == Some(0x464D4520)
}

pub(crate) fn is_wmf(bytes: &[u8]) -> bool {
    if bytes.len() >= 4 && bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
        return true;
    }
    let Some(mt_type) = u16_le(bytes, 0) else {
        return false;
    };
    let Some(header_size) = u16_le(bytes, 2) else {
        return false;
    };
    let Some(version) = u16_le(bytes, 4) else {
        return false;
    };
    (mt_type == 1 || mt_type == 2) && header_size == 9 && (version == 0x0100 || version == 0x0300)
}

fn u16_le(bytes: &[u8], at: usize) -> Option<u16> {
    bytes
        .get(at..at + 2)?
        .try_into()
        .ok()
        .map(u16::from_le_bytes)
}

fn u32_le(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 4)?
        .try_into()
        .ok()
        .map(u32::from_le_bytes)
}

#[cfg(windows)]
pub(crate) fn decode_wic_raster(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    win::decode(bytes)
}

#[cfg(not(windows))]
pub(crate) fn decode_wic_raster(_: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    None
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    const S_OK: i32 = 0;
    const S_FALSE: i32 = 1;
    const RPC_E_CHANGED_MODE: i32 = 0x8001_0106u32 as i32;
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const MAX_PX: u32 = 4096;
    const WIC_DECODE_METADATA_ON_DEMAND: u32 = 0;
    const WIC_BITMAP_DITHER_NONE: u32 = 0;
    const WIC_BITMAP_PALETTE_CUSTOM: u32 = 0;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_WIC_IMAGING_FACTORY: Guid = Guid {
        data1: 0xcacaf262,
        data2: 0x9370,
        data3: 0x4615,
        data4: [0xa1, 0x3b, 0x9f, 0x55, 0x39, 0xda, 0x4c, 0x0a],
    };
    const IID_IWIC_IMAGING_FACTORY: Guid = Guid {
        data1: 0xec5ec8a9,
        data2: 0xc395,
        data3: 0x4314,
        data4: [0x9c, 0x77, 0x54, 0xd7, 0xa9, 0x35, 0xff, 0x70],
    };
    const GUID_WIC_PIXEL_FORMAT_32BPP_BGRA: Guid = Guid {
        data1: 0x6fddc324,
        data2: 0x4e03,
        data3: 0x4bfe,
        data4: [0xb1, 0x85, 0x3d, 0x77, 0x76, 0x8d, 0xc9, 0x10],
    };

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> i32;
        fn CoCreateInstance(
            clsid: *const Guid,
            outer: *mut c_void,
            context: u32,
            iid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
        fn CreateStreamOnHGlobal(
            handle: *mut c_void,
            delete_on_release: i32,
            stream: *mut *mut c_void,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(handle: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(handle: *mut c_void) -> i32;
        fn GlobalFree(handle: *mut c_void) -> *mut c_void;
    }

    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
    type CreateDecoderFromStreamFn = unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *const Guid,
        u32,
        *mut *mut c_void,
    ) -> i32;
    type GetFrameFn = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
    type CreateFormatConverterFn = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    type ConverterInitFn = unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *const Guid,
        u32,
        *mut c_void,
        f64,
        u32,
    ) -> i32;
    type GetSizeFn = unsafe extern "system" fn(*mut c_void, *mut u32, *mut u32) -> i32;
    type CopyPixelsFn =
        unsafe extern "system" fn(*mut c_void, *const c_void, u32, u32, *mut u8) -> i32;

    unsafe fn vtbl(this: *mut c_void) -> *const usize {
        *(this as *const *const usize)
    }

    unsafe fn release(this: *mut c_void) {
        if this.is_null() {
            return;
        }
        let f: ReleaseFn = std::mem::transmute(*vtbl(this).add(2));
        f(this);
    }

    fn ensure_com() -> bool {
        unsafe {
            let hr = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
            hr == S_OK || hr == S_FALSE || hr == RPC_E_CHANGED_MODE
        }
    }

    pub fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        if bytes.is_empty() || !ensure_com() {
            return None;
        }
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if handle.is_null() {
                return None;
            }
            let locked = GlobalLock(handle);
            if locked.is_null() {
                GlobalFree(handle);
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), locked.cast(), bytes.len());
            GlobalUnlock(handle);
            let mut stream = std::ptr::null_mut();
            if CreateStreamOnHGlobal(handle, 1, &mut stream) != 0 || stream.is_null() {
                GlobalFree(handle);
                return None;
            }
            let mut factory = std::ptr::null_mut();
            if CoCreateInstance(
                &CLSID_WIC_IMAGING_FACTORY,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_IWIC_IMAGING_FACTORY,
                &mut factory,
            ) != S_OK
                || factory.is_null()
            {
                release(stream);
                return None;
            }
            let mut decoder = std::ptr::null_mut();
            let create_decoder: CreateDecoderFromStreamFn =
                std::mem::transmute(*vtbl(factory).add(4));
            let ok_dec = create_decoder(
                factory,
                stream,
                std::ptr::null(),
                WIC_DECODE_METADATA_ON_DEMAND,
                &mut decoder,
            );
            release(stream);
            if ok_dec != S_OK || decoder.is_null() {
                release(factory);
                return None;
            }
            let mut frame = std::ptr::null_mut();
            let get_frame: GetFrameFn = std::mem::transmute(*vtbl(decoder).add(13));
            let ok_frame = get_frame(decoder, 0, &mut frame);
            release(decoder);
            if ok_frame != S_OK || frame.is_null() {
                release(factory);
                return None;
            }
            let mut converter = std::ptr::null_mut();
            let create_conv: CreateFormatConverterFn = std::mem::transmute(*vtbl(factory).add(10));
            let ok_conv = create_conv(factory, &mut converter);
            release(factory);
            if ok_conv != S_OK || converter.is_null() {
                release(frame);
                return None;
            }
            let init: ConverterInitFn = std::mem::transmute(*vtbl(converter).add(8));
            let ok_init = init(
                converter,
                frame,
                &GUID_WIC_PIXEL_FORMAT_32BPP_BGRA,
                WIC_BITMAP_DITHER_NONE,
                std::ptr::null_mut(),
                0.0,
                WIC_BITMAP_PALETTE_CUSTOM,
            );
            release(frame);
            if ok_init != S_OK {
                release(converter);
                return None;
            }
            let mut width = 0u32;
            let mut height = 0u32;
            let get_size: GetSizeFn = std::mem::transmute(*vtbl(converter).add(3));
            if get_size(converter, &mut width, &mut height) != S_OK
                || width == 0
                || height == 0
                || width > MAX_PX
                || height > MAX_PX
            {
                release(converter);
                return None;
            }
            let stride = width.checked_mul(4)?;
            let total = stride.checked_mul(height)? as usize;
            let mut bgra = vec![0u8; total];
            let copy: CopyPixelsFn = std::mem::transmute(*vtbl(converter).add(7));
            let ok_copy = copy(
                converter,
                std::ptr::null(),
                stride,
                total as u32,
                bgra.as_mut_ptr(),
            );
            release(converter);
            if ok_copy != S_OK {
                return None;
            }
            let mut out = Vec::with_capacity(total);
            for px in bgra.as_chunks::<4>().0 {
                out.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
            }
            Some((width, height, out))
        }
    }
}
