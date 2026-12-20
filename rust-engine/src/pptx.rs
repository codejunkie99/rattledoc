//! Zero-dependency OOXML `.pptx` (PowerPoint / Keynote / Google Slides) generator.
//! Packs Retina Inter 4.1 PNG slides into a standards-compliant ECMA-376 OpenXML presentation archive.

use crate::deflate::encode_png_compressed;
use crate::hd_render::render_scene_hd_rich;
use crate::img_embed::extract_rich_content;
use crate::media::{apply_brand_kit, preprocess_markdown_links, BrandKit};
use crate::rt_core::{layout, model::Rgb, parser, png};
use crate::zip::{build_zip, ZipEntry};
use std::time::Instant;

/// Render a `.rdoc` document into a valid PowerPoint / Google Slides `.pptx` byte vector.
pub fn render_pptx_native(rdoc: &str, kit: &BrandKit) -> (Vec<u8>, usize, f64) {
    let t0 = Instant::now();
    let branded = apply_brand_kit(rdoc, kit);
    let (link_clean, _links) = preprocess_markdown_links(&branded);
    let (rich_rdoc, assets) = extract_rich_content(
        &link_clean,
        kit.base_dir.as_deref(),
        kit.font_path.as_deref(),
        kit.watermark.as_deref(),
        kit.logo_base64.as_deref(),
    );
    let doc = parser::parse_document(rich_rdoc.as_bytes());
    let dl = layout::layout_document(&doc);

    // Determine slide EMU dimensions from page 0 (1 pt = 12700 EMU; centipoints / 100 * 12700 = cpt * 127)
    let (cx_emu, cy_emu): (u64, u64) = if let Some(p0) = dl.pages.first() {
        let w = (p0.width as u64).saturating_mul(127);
        let h = (p0.height as u64).saturating_mul(127);
        (w.max(914_400), h.max(914_400))
    } else {
        (12_192_000, 6_858_000) // Standard 16:9 widescreen (13.333" x 7.5")
    };

    let mut slide_pngs: Vec<Vec<u8>> = Vec::with_capacity(dl.pages.len().max(1));
    if dl.pages.is_empty() {
        let blank = png::canvas::Canvas::new(1280, 720, Rgb::WHITE);
        slide_pngs.push(encode_png_compressed(blank.w, blank.h, &blank.pixels));
    } else {
        for page in &dl.pages {
            let (w, h) = png::default_pixel_dims(page);
            let mut canvas = png::canvas::Canvas::new(w, h, page.bg);
            render_scene_hd_rich(&mut canvas, page, &dl.text, &assets);
            slide_pngs.push(encode_png_compressed(canvas.w, canvas.h, &canvas.pixels));
        }
    }

    let n = slide_pngs.len();
    let mut files: Vec<(String, Vec<u8>)> = Vec::with_capacity(n * 3 + 10);

    // 1. [Content_Types].xml
    let mut ct = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Default Extension="png" ContentType="image/png"/>
  <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
  <Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
  <Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
  <Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
"#,
    );
    for idx in 1..=n {
        ct.push_str(&format!(
            "  <Override PartName=\"/ppt/slides/slide{idx}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>\n"
        ));
    }
    ct.push_str("</Types>\n");
    files.push(("[Content_Types].xml".into(), ct.into_bytes()));

    // 2. _rels/.rels
    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
</Relationships>
"#;
    files.push(("_rels/.rels".into(), root_rels.as_bytes().to_vec()));

    // 3. ppt/presentation.xml & ppt/_rels/presentation.xml.rels
    let mut sld_id_lst = String::new();
    let mut pres_rels = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>
"#,
    );
    for idx in 1..=n {
        let rid = idx + 1;
        let sid = 255 + idx;
        sld_id_lst.push_str(&format!(
            "    <p:sldId id=\"{sid}\" r:id=\"rId{rid}\"/>\n"
        ));
        pres_rels.push_str(&format!(
            "  <Relationship Id=\"rId{rid}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{idx}.xml\"/>\n"
        ));
    }
    pres_rels.push_str("</Relationships>\n");

    let pres_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" saveSubsetFonts="1">
  <p:sldMasterIdLst>
    <p:sldMasterId id="2147483648" r:id="rId1"/>
  </p:sldMasterIdLst>
  <p:sldIdLst>
{sld_id_lst}  </p:sldIdLst>
  <p:sldSz cx="{cx_emu}" cy="{cy_emu}"/>
  <p:notesSz cx="6858000" cy="9144000"/>
</p:presentation>
"#
    );
    files.push(("ppt/presentation.xml".into(), pres_xml.into_bytes()));
    files.push(("ppt/_rels/presentation.xml.rels".into(), pres_rels.into_bytes()));

    // 4. Minimal compliant SlideMaster, SlideLayout & Theme
    let master_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
    </p:spTree>
  </p:cSld>
  <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
  <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>
</p:sldMaster>
"#;
    let master_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>
"#;
    let layout_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank">
  <p:cSld name="Blank">
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
    </p:spTree>
  </p:cSld>
</p:sldLayout>
"#;
    let layout_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>
"#;
    let theme_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="RattleDoc">
  <a:themeElements>
    <a:clrScheme name="RattleDoc">
      <a:dk1><a:srgbClr val="0F172A"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>
      <a:dk2><a:srgbClr val="334155"/></a:dk2><a:lt2><a:srgbClr val="F8FAFC"/></a:lt2>
      <a:accent1><a:srgbClr val="2563EB"/></a:accent1><a:accent2><a:srgbClr val="0284C7"/></a:accent2>
      <a:accent3><a:srgbClr val="16A34A"/></a:accent3><a:accent4><a:srgbClr val="D97706"/></a:accent4>
      <a:accent5><a:srgbClr val="7C3AED"/></a:accent5><a:accent6><a:srgbClr val="DC2626"/></a:accent6>
      <a:hlink><a:srgbClr val="2563EB"/></a:hlink><a:folHlink><a:srgbClr val="1D4ED8"/></a:folHlink>
    </a:clrScheme>
    <a:fontScheme name="RattleDoc">
      <a:majorFont><a:latin typeface="Inter"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>
      <a:minorFont><a:latin typeface="Inter"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>
    </a:fontScheme>
    <a:fmtScheme name="RattleDoc">
      <a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst>
      <a:lnStyleLst><a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>
      <a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>
      <a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>
    </a:fmtScheme>
  </a:themeElements>
</a:theme>
"#;
    files.push(("ppt/slideMasters/slideMaster1.xml".into(), master_xml.as_bytes().to_vec()));
    files.push(("ppt/slideMasters/_rels/slideMaster1.xml.rels".into(), master_rels.as_bytes().to_vec()));
    files.push(("ppt/slideLayouts/slideLayout1.xml".into(), layout_xml.as_bytes().to_vec()));
    files.push(("ppt/slideLayouts/_rels/slideLayout1.xml.rels".into(), layout_rels.as_bytes().to_vec()));
    files.push(("ppt/theme/theme1.xml".into(), theme_xml.as_bytes().to_vec()));

    // 5. Individual slides + full-bleed Retina PNG media
    for (idx, png_bytes) in slide_pngs.into_iter().enumerate() {
        let num = idx + 1;
        let slide_xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld>
    <p:spTree>
      <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
      <p:grpSpPr/>
      <p:pic>
        <p:nvPicPr>
          <p:cNvPr id="2" name="Slide {num}"/>
          <p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr>
          <p:nvPr/>
        </p:nvPicPr>
        <p:blipFill>
          <a:blip r:embed="rId2"/>
          <a:stretch><a:fillRect/></a:stretch>
        </p:blipFill>
        <p:spPr>
          <a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx_emu}" cy="{cy_emu}"/></a:xfrm>
          <a:prstGeom prst="rect"><a:avLst/></a:prstGeom>
        </p:spPr>
      </p:pic>
    </p:spTree>
  </p:cSld>
</p:sld>
"#
        );
        let slide_rels = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/slide{num}.png"/>
</Relationships>
"#
        );
        files.push((format!("ppt/slides/slide{num}.xml"), slide_xml.into_bytes()));
        files.push((format!("ppt/slides/_rels/slide{num}.xml.rels"), slide_rels.into_bytes()));
        files.push((format!("ppt/media/slide{num}.png"), png_bytes));
    }

    let entries: Vec<ZipEntry<'_>> = files
        .iter()
        .map(|(name, data)| ZipEntry {
            name: name.as_str(),
            data: data.as_slice(),
        })
        .collect();
    let pptx_bytes = build_zip(&entries);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    (pptx_bytes, n, ms)
}
