use std::env;
use std::fs;
use std::path::PathBuf;

/// 零外部工具依赖（无需 windres/rc.exe）直接生成标准 x86_64 COFF `.rsrc` 对象文件，
/// 将 `MouseDock.manifest` 嵌入为 `RT_MANIFEST` (Type=24, ID=1, Lang=0x0409)。
fn main() {
    println!("cargo:rerun-if-changed=MouseDock.manifest");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("x86_64") {
        return;
    }

    let manifest = fs::read("MouseDock.manifest").expect("读取 MouseDock.manifest 失败");
    let obj = build_rsrc_coff_x64(&manifest);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("缺少 OUT_DIR"));
    let obj_path = out_dir.join("mousedock_manifest.o");
    fs::write(&obj_path, obj).expect("写入 manifest 资源对象失败");

    // 仅链接到主二进制目标，避免影响测试构建；MSVC 下关闭默认清单防止 CVT1100 重复资源
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=MouseDock=/MANIFEST:NO");
    }
    println!("cargo:rustc-link-arg-bin=MouseDock={}", obj_path.display());
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_rsrc_dir(buf: &mut Vec<u8>, id: u32, offset_to_data: u32) {
    // IMAGE_RESOURCE_DIRECTORY (16 bytes): 0 named entries, 1 id entry
    push_u32(buf, 0); // Characteristics
    push_u32(buf, 0); // TimeDateStamp
    push_u16(buf, 0); // MajorVersion
    push_u16(buf, 0); // MinorVersion
    push_u16(buf, 0); // NumberOfNamedEntries
    push_u16(buf, 1); // NumberOfIdEntries
    // IMAGE_RESOURCE_DIRECTORY_ENTRY (8 bytes)
    push_u32(buf, id);
    push_u32(buf, offset_to_data);
}

fn build_rsrc_coff_x64(manifest: &[u8]) -> Vec<u8> {
    let mut rsrc = Vec::with_capacity(0x58 + manifest.len() + 4);
    // Level 1 (0x00): Type = 24 (RT_MANIFEST) -> subdir at 0x18
    push_rsrc_dir(&mut rsrc, 24, 0x8000_0018);
    // Level 2 (0x18): ID = 1 (CREATEPROCESS_MANIFEST_RESOURCE_ID) -> subdir at 0x30
    push_rsrc_dir(&mut rsrc, 1, 0x8000_0030);
    // Level 3 (0x30): Lang = 0x0409 (en-US) -> data entry at 0x48
    push_rsrc_dir(&mut rsrc, 0x0409, 0x0000_0048);
    // IMAGE_RESOURCE_DATA_ENTRY (0x48, 16 bytes)
    let data_entry_offset = 0x48u32;
    let payload_offset = 0x58u32;
    push_u32(&mut rsrc, payload_offset); // OffsetToData (relocated via ADDR32NB)
    push_u32(&mut rsrc, manifest.len() as u32); // Size
    push_u32(&mut rsrc, 65001); // CodePage (UTF-8)
    push_u32(&mut rsrc, 0); // Reserved
    debug_assert_eq!(rsrc.len(), payload_offset as usize);

    rsrc.extend_from_slice(manifest);
    while rsrc.len() % 4 != 0 {
        rsrc.push(0);
    }

    let raw_data_ptr = 20u32 + 40u32; // COFF header + 1 section header
    let reloc_ptr = raw_data_ptr + rsrc.len() as u32;
    let symtab_ptr = reloc_ptr + 10u32; // 1 relocation entry (10 bytes)

    let mut obj = Vec::with_capacity(symtab_ptr as usize + 18 + 4);

    // 1) COFF File Header (20 bytes)
    push_u16(&mut obj, 0x8664); // IMAGE_FILE_MACHINE_AMD64
    push_u16(&mut obj, 1); // NumberOfSections
    push_u32(&mut obj, 0); // TimeDateStamp
    push_u32(&mut obj, symtab_ptr); // PointerToSymbolTable
    push_u32(&mut obj, 1); // NumberOfSymbols
    push_u16(&mut obj, 0); // SizeOfOptionalHeader
    push_u16(&mut obj, 0); // Characteristics

    // 2) Section Header ".rsrc" (40 bytes)
    obj.extend_from_slice(b".rsrc\0\0\0");
    push_u32(&mut obj, 0); // VirtualSize
    push_u32(&mut obj, 0); // VirtualAddress
    push_u32(&mut obj, rsrc.len() as u32); // SizeOfRawData
    push_u32(&mut obj, raw_data_ptr); // PointerToRawData
    push_u32(&mut obj, reloc_ptr); // PointerToRelocations
    push_u32(&mut obj, 0); // PointerToLinenumbers
    push_u16(&mut obj, 1); // NumberOfRelocations
    push_u16(&mut obj, 0); // NumberOfLinenumbers
    push_u32(&mut obj, 0x4000_0040); // IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ

    // 3) .rsrc raw bytes
    obj.extend_from_slice(&rsrc);

    // 4) Relocation Entry (10 bytes): IMAGE_REL_AMD64_ADDR32NB (0x0003)
    push_u32(&mut obj, data_entry_offset); // VirtualAddress inside .rsrc
    push_u32(&mut obj, 0); // SymbolTableIndex (.rsrc)
    push_u16(&mut obj, 0x0003); // IMAGE_REL_AMD64_ADDR32NB

    // 5) Symbol Table (18 bytes): static section symbol ".rsrc"
    obj.extend_from_slice(b".rsrc\0\0\0");
    push_u32(&mut obj, 0); // Value
    push_u16(&mut obj, 1); // SectionNumber (1-based)
    push_u16(&mut obj, 0); // Type
    obj.push(3); // StorageClass = IMAGE_SYM_CLASS_STATIC
    obj.push(0); // NumberOfAuxSymbols

    // 6) Empty String Table (4 bytes length field)
    push_u32(&mut obj, 4);

    obj
}
