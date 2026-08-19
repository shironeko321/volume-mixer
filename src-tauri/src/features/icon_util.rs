use base64::{engine::general_purpose, Engine as _};
use image::ImageEncoder;
use std::ffi::OsString;
use std::io::Cursor;
use std::os::windows::ffi::OsStringExt;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::System::ProcessStatus::GetModuleFileNameExW;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};
use windows::Win32::UI::Shell::ExtractAssociatedIconW;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

fn get_process_path(pid: u32) -> Result<String, String> {
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid)
            .map_err(|e| format!("Gagal membuka proses: {}", e))?;

        let mut filename_buf = [0u16; 260];
        let len = GetModuleFileNameExW(handle, None, &mut filename_buf);

        if len == 0 {
            return Err("Gagal mendapatkan path modul proses.".into());
        }

        let os_string = OsString::from_wide(&filename_buf[..len as usize]);
        os_string
            .into_string()
            .map_err(|_| "Gagal mengkonversi path ke UTF-8".into())
    }
}

fn hicon_to_base64(hicon: HICON) -> Result<String, String> {
    unsafe {
        let hdc: HDC = GetDC(None);
        let mem_dc: HDC = CreateCompatibleDC(hdc);

        // Ukuran standar ikon aplikasi (biasanya 32x32)
        let width = 32;
        let height = 32;

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // Negatif agar top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbitmap: HBITMAP = windows::Win32::Graphics::Gdi::CreateDIBSection(
            hdc,
            &mut bmi,
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        )
        .map_err(|e| format!("Gagal membuat DIB section: {}", e))?;

        let old_obj = windows::Win32::Graphics::Gdi::SelectObject(mem_dc, hbitmap);

        // Gambar HICON ke memory DC
        let _ = windows::Win32::UI::WindowsAndMessaging::DrawIconEx(
            mem_dc,
            0,
            0,
            hicon,
            width,
            height,
            0,
            None,
            windows::Win32::UI::WindowsAndMessaging::DI_NORMAL,
        );

        let mut buffer = vec![0u8; (width * height * 4) as usize];
        GetDIBits(
            mem_dc,
            hbitmap,
            0,
            height as u32,
            Some(buffer.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        // Konversi BGRA ke RGBA (karena GDI menyimpan dalam format BGRA)
        for chunk in buffer.chunks_exact_mut(4) {
            chunk.swap(0, 2);
        }

        // Encode ke PNG menggunakan crate `image`
        let mut png_data = Vec::new();
        let mut cursor = Cursor::new(&mut png_data);
        image::codecs::png::PngEncoder::new(&mut cursor)
            .write_image(
                &buffer,
                width as u32,
                height as u32,
                image::ColorType::Rgba8.into(),
            )
            .map_err(|e| format!("Gagal encode PNG: {}", e))?;

        // Bersihkan GDI objects
        windows::Win32::Graphics::Gdi::SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(hbitmap);
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, hdc);

        // Ubah ke Base64
        Ok(general_purpose::STANDARD.encode(&png_data))
    }
}

pub fn get_icon_base64_by_pid(pid: u32) -> Result<String, String> {
    // 1. Dapatkan path file .exe dari PID
    let path = get_process_path(pid)?;

    unsafe {
        let hstring_path = windows::core::HSTRING::from(path);
        let wide_source = hstring_path.as_wide();

        // Siapkan buffer dengan fixed-size array [u16; 128] sesuai yang diminta fungsi Win32
        let mut wide_path = [0u16; 128];

        if wide_source.len() >= wide_path.len() {
            return Err("Path file terlalu panjang untuk buffer ikon.".into());
        }

        // Salin data ke dalam array
        wide_path[..wide_source.len()].copy_from_slice(wide_source);

        let mut icon_index = 0u16;

        // 2. Ekstrak ikon menjadi HICON (menerima &mut [u16; 128])
        let hicon = ExtractAssociatedIconW(None, &mut wide_path, &mut icon_index);
        if hicon.is_invalid() {
            return Err("Gagal mengekstrak ikon dari path file executable.".into());
        }

        // 3. Konversi HICON ke Base64
        let result = hicon_to_base64(hicon);

        // 4. Pastikan handle HICON dihancurkan untuk mencegah memory leak
        let _ = DestroyIcon(hicon);

        result
    }
}
