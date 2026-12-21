//! ooxp：用领域 JSON 对 OOXML 做 inspect / create / apply / exportMedia / exportChartData / exportChartImage / exportSparklineImage / exportSheetImage / exportSlideImage / exportPageImage / help。
// apply / inspect 会同时传入包、脏部件和领域字段，参数经常超过 7 个，不另包一层上下文结构。
// 其余 rustc 1.100 样式告警放在工作区 Cargo.toml 的 lints 里，集成测试也吃得到。
#![allow(clippy::too_many_arguments)]

mod chart;
mod dispatch;
mod docx;
mod drawing_geom;
mod drawing_line;
mod drawing_math;
mod drawing_shape;
mod drawing_text;
mod error;
mod group_xfrm;
mod help;
mod host_env;
mod host_files;
mod image;
mod ink;
mod json;
mod model3d;
mod ole;
mod op_fields;
mod opc;
mod password;
pub(crate) mod pptx;
mod props;
mod raster;
pub(crate) mod render_dpi;
mod shape_runs;
mod shape_tile;
mod smartart;
mod svg;
mod text_span;
mod theme;
mod xlsx;
mod xml;

#[cfg(not(target_arch = "wasm32"))]
pub use dispatch::run;
pub use dispatch::{run_bytes, ByteOutput};
pub use error::{io_path, peek_lang, Error, ErrorCode, Lang};
pub use host_env::{install as install_clock, EnvGuard};
pub use json::{
    dry_run_json, dry_run_value, envelope_fields, written_json, written_json_with_paths, Action,
    RunOutput,
};
pub use model3d::sample_glb;

#[cfg(test)]
mod facade_tests;
