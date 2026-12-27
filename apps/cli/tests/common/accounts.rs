//! Saved accounts in a profile of a test: subscription sign-ins under DPAPI, as the program saves
//! them, each of which can reach a mock Provider of its own.

/// Seeds saved plan accounts of one Provider, each a label, an ID and a
/// grant, into an isolated profile, protecting every grant with DPAPI under
/// the store's own entropy binding. The first account is the default.
pub fn seed_plan_accounts(
    profile: &std::path::Path,
    provider: &str,
    accounts: &[(&str, &str, serde_json::Value)],
) {
    use std::ptr;
    #[repr(C)]
    struct Blob {
        size: u32,
        data: *mut u8,
    }
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            data_in: *const Blob,
            description: *const u16,
            entropy: *const Blob,
            reserved: *mut std::ffi::c_void,
            prompt: *const std::ffi::c_void,
            flags: u32,
            data_out: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    }
    let rows: Vec<_> = accounts
        .iter()
        .enumerate()
        .map(|(at, (label, id, grant))| {
            let bytes = serde_json::to_vec(grant).unwrap();
            let binding = format!("ryuzi credential: {provider}:{id}:plan");
            let input = Blob {
                size: bytes.len() as u32,
                data: bytes.as_ptr().cast_mut(),
            };
            let entropy = Blob {
                size: binding.len() as u32,
                data: binding.as_ptr().cast_mut(),
            };
            let mut output = Blob {
                size: 0,
                data: ptr::null_mut(),
            };
            let done = unsafe {
                CryptProtectData(
                    &input,
                    ptr::null(),
                    &entropy,
                    ptr::null_mut(),
                    ptr::null(),
                    0x1,
                    &mut output,
                )
            };
            assert_ne!(done, 0, "CryptProtectData failed");
            let blob =
                unsafe { std::slice::from_raw_parts(output.data, output.size as usize) }.to_vec();
            unsafe { LocalFree(output.data.cast()) };
            let hex: String = blob.iter().map(|byte| format!("{byte:02x}")).collect();
            serde_json::json!({
                "id": id,
                "label": label,
                "method": "plan",
                "dpapi": hex,
                "revision": format!("rev-seeded-{}", at + 1),
            })
        })
        .collect();
    std::fs::create_dir_all(profile).unwrap();
    let mut file = serde_json::Map::new();
    file.insert(
        provider.to_owned(),
        serde_json::json!({"default": accounts[0].1, "accounts": rows}),
    );
    std::fs::write(
        profile.join("credentials.json"),
        serde_json::to_string(&file).unwrap(),
    )
    .unwrap();
}
