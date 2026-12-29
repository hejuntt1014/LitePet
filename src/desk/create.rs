//! New files are claimed with CREATE_NEW. Office files have real OOXML
//! packages and never rely on installing or launching an Office application.
use super::files::{Entry, Root};
use anyhow::{Result, bail, ensure};
use std::{
    fs::{self, File},
    io::{self, Cursor, Write},
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn office(word: bool) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, body: &str| -> Result<()> {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )?;
        zip.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#)?;
        zip.write_all(body.as_bytes())?;
        Ok(())
    };
    let (target, parts) = if word {
        (
            "word/document.xml",
            r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
        )
    } else {
        (
            "xl/workbook.xml",
            r#"<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#,
        )
    };
    add(
        "[Content_Types].xml",
        &format!(
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>{parts}</Types>"#
        ),
    )?;
    let rel = |kind: &str, path: &str| {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{path}"/></Relationships>"#
        )
    };
    add("_rels/.rels", &rel("officeDocument", target))?;
    if word {
        add(
            target,
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p/><w:sectPr/></w:body></w:document>"#,
        )?;
    } else {
        add(
            target,
            r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        )?;
        add(
            "xl/_rels/workbook.xml.rels",
            &rel("worksheet", "worksheets/sheet1.xml"),
        )?;
        add(
            "xl/worksheets/sheet1.xml",
            r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData/></worksheet>"#,
        )?;
    }
    Ok(zip.finish()?.into_inner())
}

pub(super) fn new(root: &Root, kind: &str) -> Result<Entry> {
    let (name, ext, data) = match kind {
        "folder" => ("新建文件夹", "", None),
        "txt" => ("新建文本文档", ".txt", Some(Vec::new())),
        "docx" => ("新建 Word 文档", ".docx", Some(office(true)?)),
        "xlsx" => ("新建 Excel 工作表", ".xlsx", Some(office(false)?)),
        _ => bail!("请选择支持的文件类型"),
    };
    make(root, name, ext, data.as_deref())
}

pub(super) fn image(root: &Root, bytes: &[u8]) -> Result<Entry> {
    ensure!(
        bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() <= 64 * 1024 * 1024,
        "剪贴板图片无效或过大"
    );
    let name = chrono::Local::now().format("图片 %m-%d %H%M%S").to_string();
    make(root, &name, ".png", Some(bytes))
}

fn make(root: &Root, stem: &str, ext: &str, data: Option<&[u8]>) -> Result<Entry> {
    let _pin = root.pin()?;
    for i in 1..=10000 {
        let filename = if i == 1 {
            format!("{stem}{ext}")
        } else {
            format!("{stem} ({i}){ext}")
        };
        let path = root.path.join(filename);
        let created = if data.is_some() {
            File::create_new(&path).map(Some)
        } else {
            fs::create_dir(&path).map(|_| None)
        };
        match created {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
            Ok(Some(mut file)) => {
                file.write_all(data.unwrap_or_default())?;
                file.sync_all()?;
            }
            Ok(None) => {}
        }
        return root.entry(path);
    }
    bail!("同名项目太多，请先整理文件")
}
