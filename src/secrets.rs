// Current-user DPAPI protection. The caller owns the protected file or database.
use std::{io, ptr, slice};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    },
};

pub fn protect(input: &[u8]) -> io::Result<Vec<u8>> {
    transform(input, true)
}

pub fn unprotect(input: &[u8]) -> io::Result<Vec<u8>> {
    transform(input, false)
}

fn transform(input: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: input
            .len()
            .try_into()
            .map_err(|_| io::Error::other("Credential too large"))?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let result = slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        if !encrypt {
            for offset in 0..output.cbData as usize {
                ptr::write_volatile(output.pbData.add(offset), 0);
            }
        }
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}
