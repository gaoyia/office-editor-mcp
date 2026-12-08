//! exportPageImage：没有字的页画成白 PNG。单节多段（可空段、段前段后、左缩进、拉丁空格换行）不透明 Calibri 可画；显式 line/lineRule 仍 NI。表（填色/single·nil 边、默认单元格边距、表内拉丁 Calibri）可画；合并/表样式仍 NI。

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use ooxp::{run, ErrorCode, Lang, RunOutput};
use serde_json::json;
use zip::{ZipArchive, ZipWriter};

static SEQ: AtomicU32 = AtomicU32::new(0);


mod suite_00;
mod suite_01;
mod suite_02;
mod suite_03;
mod suite_04;
mod suite_05;
mod suite_06;
mod suite_07;

#[allow(unused_imports)]
use suite_00::*;
#[allow(unused_imports)]
use suite_01::*;
#[allow(unused_imports)]
use suite_02::*;
#[allow(unused_imports)]
use suite_03::*;
#[allow(unused_imports)]
use suite_04::*;
#[allow(unused_imports)]
use suite_05::*;
#[allow(unused_imports)]
use suite_06::*;
#[allow(unused_imports)]
use suite_07::*;
