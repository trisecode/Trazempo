//! One immutable IOSurface per submitted picture. AppKit and Core Animation
//! may retain old pictures; the mutable workspace bitmap never escapes.
use super::*;
type Ref = *const std::ffi::c_void;

#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    static kCVPixelBufferIOSurfacePropertiesKey: Ref;
    fn CVPixelBufferCreate(
        allocator: Ref,
        w: usize,
        h: usize,
        fmt: u32,
        attrs: Ref,
        out: *mut Ref,
    ) -> i32;
    fn CVPixelBufferGetIOSurface(buf: Ref) -> Ref;
    fn CVPixelBufferLockBaseAddress(buf: Ref, flags: usize) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buf: Ref, flags: usize) -> i32;
    fn CVPixelBufferGetBaseAddress(buf: Ref) -> *mut u8;
    fn CVPixelBufferGetBytesPerRow(buf: Ref) -> usize;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(ptr: Ref);
}

struct Buffer(Ref);
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

impl Buffer {
    fn from_rgba(w: usize, h: usize, rgba: &[u8]) -> RenderResult<Self> {
        let row = w.checked_mul(4).ok_or("invalid row width")?;
        if row == 0 || h == 0 || row.checked_mul(h) != Some(rgba.len()) {
            return Err("invalid canvas dimensions".into());
        }
        // An empty IOSurface properties dictionary requests shareable storage.
        unsafe {
            let empty: Retained<AnyObject> = msg_send![class!(NSDictionary), dictionary];
            let attrs: Retained<AnyObject> = msg_send![class!(NSDictionary),dictionaryWithObject:&*empty,forKey:&*kCVPixelBufferIOSurfacePropertiesKey.cast::<AnyObject>()];
            let mut raw = ptr::null();
            if CVPixelBufferCreate(
                ptr::null(),
                w,
                h,
                u32::from_be_bytes(*b"BGRA"),
                (&*attrs as *const AnyObject).cast(),
                &mut raw,
            ) != 0
                || raw.is_null()
            {
                return Err("cannot allocate canvas surface".into());
            }
            let buf = Self(raw);
            if CVPixelBufferLockBaseAddress(raw, 0) != 0 {
                return Err("cannot lock canvas surface".into());
            }
            let stride = CVPixelBufferGetBytesPerRow(raw);
            let dst = CVPixelBufferGetBaseAddress(raw);
            let valid = !dst.is_null()
                && stride >= row
                && stride
                    .checked_mul(h)
                    .is_some_and(|n| n <= isize::MAX as usize);
            if valid {
                // The base address is writable only under the lock. Skip row padding.
                for (y, src) in rgba.chunks_exact(row).enumerate() {
                    let out = std::slice::from_raw_parts_mut(dst.add(y * stride), row);
                    out.copy_from_slice(src);
                    for px in out.chunks_exact_mut(4) {
                        px.swap(0, 2);
                    }
                }
            }
            if CVPixelBufferUnlockBaseAddress(raw, 0) != 0 || !valid {
                return Err("invalid canvas surface storage".into());
            }
            Ok(buf)
        }
    }
}

pub(crate) struct Layer(Retained<AnyObject>);
impl Layer {
    pub(crate) fn mount(view: &NSImageView, bitmap: &NSBitmapImageRep) -> RenderResult<Self> {
        let layer = Self(unsafe { msg_send![class!(CALayer), layer] });
        view.setImage(None);
        // Setting the layer before wantsLayer makes this a layer-hosting view.
        unsafe {
            let _: () = msg_send![view,setLayer:&*layer.0];
        }
        view.setWantsLayer(true);
        layer.present(bitmap)?;
        Ok(layer)
    }
    pub(crate) fn present(&self, bitmap: &NSBitmapImageRep) -> RenderResult<()> {
        let w = bitmap.pixelsWide() as usize;
        let h = bitmap.pixelsHigh() as usize;
        let len = w
            .checked_mul(h)
            .and_then(|n| n.checked_mul(4))
            .filter(|&n| n <= isize::MAX as usize)
            .ok_or("invalid canvas size")?;
        let data = bitmap.bitmapData();
        if data.is_null() || bitmap.bytesPerRow() as usize != w * 4 {
            return Err("invalid canvas stride".into());
        }
        // canvas_bitmap creates packed RGBA8. Only the main thread touches it.
        let buf = Buffer::from_rgba(w, h, unsafe { std::slice::from_raw_parts(data, len) })?;
        unsafe {
            let surface = CVPixelBufferGetIOSurface(buf.0);
            if surface.is_null() {
                return Err("missing canvas surface".into());
            }
            // CALayer retains the IOSurface on assignment. Disable cross-fades.
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction),setDisableActions:true];
            let _: () = msg_send![&self.0,setContents:&*surface.cast::<AnyObject>()];
            let _: () = msg_send![class!(CATransaction), commit];
        }
        Ok(())
    }
}

#[test]
fn layer_surface_preserves_top_down_pixels_alpha_and_padded_rows() {
    let pixels = [17, 5, 1, 20, 0, 0, 0, 0, 42, 10, 2, 255, 3, 4, 6, 9];
    let buffer = Buffer::from_rgba(2, 2, &pixels).unwrap();
    unsafe {
        assert!(!CVPixelBufferGetIOSurface(buffer.0).is_null());
        assert_eq!(CVPixelBufferLockBaseAddress(buffer.0, 0), 0);
        let ptr = CVPixelBufferGetBaseAddress(buffer.0);
        let stride = CVPixelBufferGetBytesPerRow(buffer.0);
        assert!(stride >= 8);
        assert_eq!(
            std::slice::from_raw_parts(ptr, 8),
            [1, 5, 17, 20, 0, 0, 0, 0]
        );
        assert_eq!(
            std::slice::from_raw_parts(ptr.add(stride), 8),
            [2, 10, 42, 255, 6, 4, 3, 9]
        );
        assert_eq!(CVPixelBufferUnlockBaseAddress(buffer.0, 0), 0);
    }
}
