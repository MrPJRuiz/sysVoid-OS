//! Native verification stages a linker-produced Windows-format fixture only as data.
pub fn verify() {
    let result = (|| {
        let image = crate::pe::Image::parse(include_bytes!("../assets/pe/return42.exe"))?;
        if image.subsystem() != crate::pe::Subsystem::Console
            || image.image_size() != 8192
            || image.entry_rva() != 0x1000
            || image.preferred_base() != 0x140000000
            || image.rva_bytes(0x1000, 6)? != b"\xb8\x2a\0\0\0\xc3"
            || image.directory(1).is_none_or(|d| d.size != 0)
            || image.sections().any(|s| {
                !s.readable() || !s.executable() || s.writable() || s.name[..5] != *b".text"
            })
        {
            return Err(crate::pe::Error::Header);
        }
        let mut output = [0xa5; 8192];
        image.stage_into(&mut output)?;
        if &output[4096..4102] != b"\xb8\x2a\0\0\0\xc3"
            || output[512..4096]
                .iter()
                .chain(&output[4608..])
                .any(|&b| b != 0)
        {
            return Err(crate::pe::Error::Section);
        }
        Ok(())
    })();
    if result.is_err() {
        crate::serial::write(b"sysVoid: PE32+ data staging self-test failed\r\n");
        crate::halt();
    }
    crate::serial::write(
        b"sysVoid: PE32+ x64 inspected and staged as data; execution disabled\r\n",
    );
    #[cfg(feature = "pe-imports-self-test")]
    {
        if !verify_imports() {
            crate::serial::write(b"sysVoid: PE32+ import inspection self-test failed\r\n");
            crate::halt();
        }
        crate::serial::write(
            b"sysVoid: PE32+ named and ordinal imports inspected; binding disabled\r\n",
        );
    }
}

#[cfg(feature = "pe-imports-self-test")]
fn verify_imports() -> bool {
    let Ok(image) = crate::pe::Image::parse(include_bytes!("../assets/pe/imports.exe")) else {
        return false;
    };
    let Ok(plan) = crate::pe_imports::Plan::parse(&image) else {
        return false;
    };
    let Some(module) = plan.modules().next() else {
        return false;
    };
    let mut requests = plan.imports();
    plan.modules().count() == 1
        && module.name == b"SysVoidFixture.dll"
        && module.count == 2
        && module.first == 0
        && requests.next().is_some_and(|r| {
            r.module == 0
                && r.iat_rva == 0x2040
                && r.symbol
                    == crate::pe_imports::Symbol::Name {
                        hint: 1,
                        name: b"AddOne",
                    }
        })
        && requests.next().is_some_and(|r| {
            r.module == 0
                && r.iat_rva == 0x2048
                && r.symbol == crate::pe_imports::Symbol::Ordinal(7)
        })
        && requests.next().is_none()
}
