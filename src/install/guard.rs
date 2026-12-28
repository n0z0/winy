//! Which antivirus is on duty, asked from Windows' Security Center: when a step was refused, that is the program to look into.
//! Only for the window, the log and the report that a person copies; nothing is sent. Windows Server has no Security Center.
use std::sync::OnceLock;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::SecurityCenter::{IWSCProductList, WSC_SECURITY_PRODUCT_STATE_ON, WSC_SECURITY_PROVIDER_ANTIVIRUS, WSCProductList};

/// Their names, asked once per run.
pub(crate) fn antivirus() -> &'static str {
    static NAMES: OnceLock<String> = OnceLock::new();
    NAMES.get_or_init(|| on_duty().unwrap_or_default().join(", "))
}

fn on_duty() -> windows::core::Result<Vec<String>> {
    let mut names = vec![];
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // fails when this thread already has another kind: either will do
        let list: IWSCProductList = CoCreateInstance(&WSCProductList, None, CLSCTX_INPROC_SERVER)?;
        list.Initialize(WSC_SECURITY_PROVIDER_ANTIVIRUS)?;
        for i in 0..list.Count()?.max(0) as u32 {
            let product = list.get_Item(i)?;
            let name = product.ProductName()?.to_string().trim().to_string();
            if product.ProductState()? == WSC_SECURITY_PRODUCT_STATE_ON && !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    Ok(names)
}
