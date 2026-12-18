use std::env;
use std::fs;
use std::path::PathBuf;

/// 零外部工具依赖（无需 windres/rc.exe）直接生成标准 x86_64 COFF `.rsrc` 对象文件：
/// - `RT_ICON` (Type=3, ID=1..N) + `RT_GROUP_ICON` (Type=14, ID=1)：嵌入 `assets/app.ico` 软件图标
/// - `RT_MANIFEST` (Type=24, ID=1)：嵌入 `MouseDock.manifest`（`asInvoker`、`PerMonitorV2`）
fn main() {
    println!("cargo:rerun-if-changed=MouseDock.manifest");
    println!("cargo:rerun-if-changed=assets/app.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("x86_64") {
        return;
    }

    let manifest = fs::read("MouseDock.manifest").expect("读取 MouseDock.manifest 失败");
    let ico_bytes = fs::read("assets/app.ico").expect("读取 assets/app.ico 失败");
    let (icons, group_icon) = parse_ico(&ico_bytes);

    // PE 资源树要求 Type ID 严格升序：3 (RT_ICON) < 14 (RT_GROUP_ICON) < 24 (RT_MANIFEST)
    let mut types: Vec<(u32, Vec<(u32, Vec<u8>)>)> = Vec::new();
    if !icons.is_empty() {
        let icon_entries: Vec<(u32, Vec<u8>)> = icons
            .into_iter()
            .enumerate()
            .map(|(i, data)| ((i + 1) as u32, data))
            .collect();
        types.push((3, icon_entries));
        types.push((14, vec![(1, group_icon)]));
    }
    types.push((24, vec![(1, manifest)]));

    let obj = build_rsrc_coff_x64(&types);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("缺少 OUT_DIR"));
    let obj_path = out_dir.join("mousedock_resources.o");
    fs::write(&obj_path, obj).expect("写入资源对象失败");

    // 仅链接到主二进制目标，避免影响测试构建；MSVC 下关闭默认清单防止 CVT1100 重复资源
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=MouseDock=/MANIFEST:NO");
    }
    println!("cargo:rustc-link-arg-bin=MouseDock={}", obj_path.display());
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn parse_ico(ico: &[u8]) -> (Vec<Vec<u8>>, Vec<u8>) {
    assert!(ico.len() >= 6, "app.ico 格式无效");
    let count = read_u16(ico, 4) as usize;
    assert!(count > 0 && ico.len() >= 6 + count * 16, "app.ico 目录无效");

    let mut icons = Vec::with_capacity(count);
    let mut grp = Vec::with_capacity(6 + count * 14);
    grp.extend_from_slice(&ico[0..6]); // idReserved, idType=1, idCount

    for i in 0..count {
        let e = 6 + i * 16;
        let bytes_in_res = read_u32(ico, e + 8) as usize;
        let image_offset = read_u32(ico, e + 12) as usize;
        assert!(image_offset + bytes_in_res <= ico.len(), "app.ico 图像偏移越界");
        icons.push(ico[image_offset..image_offset + bytes_in_res].to_vec());

        // GRPICONDIRENTRY (14 bytes): 复制前 12 字节 + u16 nId (1-based)
        grp.extend_from_slice(&ico[e..e + 12]);
        let res_id = (i + 1) as u16;
        grp.extend_from_slice(&res_id.to_le_bytes());
    }
    (icons, grp)
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn write_u32_at(buf: &mut [u8], pos: usize, v: u32) {
    buf[pos..pos + 4].copy_from_slice(&v.to_le_bytes());
}

fn write_dir_header(buf: &mut Vec<u8>, id_count: u16) {
    push_u32(buf, 0); // Characteristics
    push_u32(buf, 0); // TimeDateStamp
    push_u16(buf, 0); // MajorVersion
    push_u16(buf, 0); // MinorVersion
    push_u16(buf, 0); // NumberOfNamedEntries
    push_u16(buf, id_count); // NumberOfIdEntries
}

/// 构造多类型、多 ID 标准 PE/COFF `.rsrc` 节对象（x86_64）。
fn build_rsrc_coff_x64(types: &[(u32, Vec<(u32, Vec<u8>)>)]) -> Vec<u8> {
    let mut rsrc: Vec<u8> = Vec::new();
    let mut reloc_offsets: Vec<u32> = Vec::new();

    // Level 1: Type 目录
    write_dir_header(&mut rsrc, types.len() as u16);
    let mut l1_entry_pos = Vec::with_capacity(types.len());
    for &(ty_id, _) in types {
        push_u32(&mut rsrc, ty_id);
        l1_entry_pos.push(rsrc.len());
        push_u32(&mut rsrc, 0); // 回填 Level 2 目录偏移 | 0x8000_0000
    }

    // Level 2: Name/ID 目录
    let mut l2_entry_slots: Vec<(usize, &(u32, Vec<u8>))> = Vec::new();
    for (ti, (_, items)) in types.iter().enumerate() {
        let l2_off = rsrc.len() as u32;
        write_u32_at(&mut rsrc, l1_entry_pos[ti], 0x8000_0000 | l2_off);
        write_dir_header(&mut rsrc, items.len() as u16);
        for item in items {
            push_u32(&mut rsrc, item.0);
            l2_entry_slots.push((rsrc.len(), item));
            push_u32(&mut rsrc, 0); // 回填 Level 3 目录偏移 | 0x8000_0000
        }
    }

    // Level 3: Language 目录 (0x0409 en-US)
    let mut l3_entry_slots: Vec<(usize, &[u8])> = Vec::with_capacity(l2_entry_slots.len());
    for (slot_pos, item) in l2_entry_slots {
        let l3_off = rsrc.len() as u32;
        write_u32_at(&mut rsrc, slot_pos, 0x8000_0000 | l3_off);
        write_dir_header(&mut rsrc, 1);
        push_u32(&mut rsrc, 0x0409);
        l3_entry_slots.push((rsrc.len(), item.1.as_slice()));
        push_u32(&mut rsrc, 0); // 回填 Data Entry 偏移
    }

    // Data Entries (IMAGE_RESOURCE_DATA_ENTRY, 每项 16 字节)
    let mut data_entry_slots: Vec<(usize, &[u8])> = Vec::with_capacity(l3_entry_slots.len());
    for (slot_pos, data) in l3_entry_slots {
        let de_off = rsrc.len() as u32;
        write_u32_at(&mut rsrc, slot_pos, de_off);
        data_entry_slots.push((rsrc.len(), data));
        reloc_offsets.push(de_off); // OffsetToData 需要 ADDR32NB 重定位
        push_u32(&mut rsrc, 0); // OffsetToData（回填）
        push_u32(&mut rsrc, data.len() as u32); // Size
        push_u32(&mut rsrc, 65001); // CodePage
        push_u32(&mut rsrc, 0); // Reserved
    }

    // Payload 字节（4 字节对齐）
    for (de_pos, data) in data_entry_slots {
        while rsrc.len() % 4 != 0 {
            rsrc.push(0);
        }
        let payload_off = rsrc.len() as u32;
        write_u32_at(&mut rsrc, de_pos, payload_off);
        rsrc.extend_from_slice(data);
    }
    while rsrc.len() % 4 != 0 {
        rsrc.push(0);
    }

    let raw_data_ptr = 20u32 + 40u32; // COFF header + 1 section header
    let reloc_ptr = raw_data_ptr + rsrc.len() as u32;
    let symtab_ptr = reloc_ptr + (reloc_offsets.len() as u32) * 10u32;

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
    push_u16(&mut obj, reloc_offsets.len() as u16); // NumberOfRelocations
    push_u16(&mut obj, 0); // NumberOfLinenumbers
    push_u32(&mut obj, 0x4000_0040); // IMAGE_SCN_CNT_INITIALIZED_DATA | IMAGE_SCN_MEM_READ

    // 3) .rsrc raw bytes
    obj.extend_from_slice(&rsrc);

    // 4) Relocation Entries (每项 10 字节: IMAGE_REL_AMD64_ADDR32NB = 0x0003)
    for off in reloc_offsets {
        push_u32(&mut obj, off);
        push_u32(&mut obj, 0); // SymbolTableIndex (.rsrc)
        push_u16(&mut obj, 0x0003);
    }

    // 5) Symbol Table (18 bytes): static section symbol ".rsrc"
    obj.extend_from_slice(b".rsrc\0\0\0");
    push_u32(&mut obj, 0);
    push_u16(&mut obj, 1);
    push_u16(&mut obj, 0);
    obj.push(3); // IMAGE_SYM_CLASS_STATIC
    obj.push(0);

    // 6) Empty String Table
    push_u32(&mut obj, 4);

    obj
}
