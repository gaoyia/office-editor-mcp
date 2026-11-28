//! 从 comments.xml 取出可画的批注正文。只覆盖作者 + 纯文本；墨迹、图、表等报 NI。

use std::collections::HashMap;

use crate::error::{Error, ErrorKind};
use crate::opc::Package;
use crate::xml::{self, Element, Node};

#[derive(Clone, Debug)]
pub(crate) struct CommentDef {
    pub author: String,
    pub text: String,
}

fn unsupported() -> Error {
    Error::with_path(ErrorKind::PageImageUnsupported, "id")
}

pub(crate) fn load_comments(
    pkg: &Package,
    doc_part: &str,
) -> Result<HashMap<String, Result<CommentDef, ()>>, Error> {
    let Some(part) = super::comments::part_name(pkg, doc_part)? else {
        return Ok(HashMap::new());
    };
    let Ok(bytes) = pkg.get(&part) else {
        return Ok(HashMap::new());
    };
    let doc = xml::parse(bytes)?;
    if doc.root.local_name() != "comments" {
        return Err(unsupported());
    }
    let mut out = HashMap::new();
    for child in doc.root.element_children() {
        if child.local_name() != "comment" {
            // 允许 MC 之类？未知子元素整页 NI，避免漏掉扩展。
            if child.local_name() == "commentEx" {
                continue;
            }
            return Err(unsupported());
        }
        let id = child
            .attr_local("id")
            .filter(|s| !s.is_empty())
            .ok_or_else(unsupported)?
            .to_string();
        let def = match parse_comment(child) {
            Ok(def) => Ok(def),
            Err(_) => Err(()),
        };
        if out.insert(id, def).is_some() {
            return Err(unsupported());
        }
    }
    Ok(out)
}

fn parse_comment(el: &Element) -> Result<CommentDef, Error> {
    let author = el.attr_local("author").unwrap_or("").to_string();
    let mut text = String::new();
    for child in el.element_children() {
        match child.local_name() {
            "p" => {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&comment_para_text(child)?);
            }
            "tbl" | "sdt" | "del" | "ins" | "moveFrom" | "moveTo" => return Err(unsupported()),
            _ => return Err(unsupported()),
        }
    }
    Ok(CommentDef { author, text })
}

fn comment_para_text(p: &Element) -> Result<String, Error> {
    let mut out = String::new();
    for child in p.element_children() {
        match child.local_name() {
            "pPr" => {}
            "r" => {
                for g in child.element_children() {
                    match g.local_name() {
                        "rPr" | "annotationRef" => {}
                        "t" => out.push_str(&element_text(g)),
                        "drawing" | "pict" | "object" | "ruby" | "tab" | "br" | "cr"
                        | "footnoteReference" | "endnoteReference" | "fldChar" | "instrText" => {
                            return Err(unsupported());
                        }
                        _ => {
                            if g.name.contains("ink") || g.local_name() == "ink" {
                                return Err(unsupported());
                            }
                            return Err(unsupported());
                        }
                    }
                }
            }
            "hyperlink" | "fldSimple" | "oMath" | "oMathPara" | "ruby" => {
                return Err(unsupported());
            }
            _ => {
                if child.name.contains("ink") || child.local_name() == "ink" {
                    return Err(unsupported());
                }
                return Err(unsupported());
            }
        }
    }
    Ok(out)
}

fn element_text(el: &Element) -> String {
    let mut s = String::new();
    for node in &el.children {
        match node {
            Node::Text(text) => s.push_str(text),
            Node::Element(child) => s.push_str(&element_text(child)),
            Node::Raw(_) => {}
        }
    }
    s
}
