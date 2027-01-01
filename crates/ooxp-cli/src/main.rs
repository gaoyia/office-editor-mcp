//! ooxp 命令行：从文件或 stdin 读领域 JSON。`mcp` 改读 JSON-RPC。

mod mcp;

use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use ooxp::{io_path, peek_lang, run, written_json_with_paths, Error, Lang, RunOutput};

#[derive(Parser, Debug)]
#[command(
    name = "ooxp",
    version,
    about = "用领域 JSON 读写 OOXML 文件",
    long_about = "用领域 JSON 读写 OOXML 文件。\n\
不带 mcp 时，成功的 JSON 写到 stdout，失败的 JSON 写到 stderr，请求错误的退出码是 2。\n\
locale 高于 --lang，再高于环境变量 OOXP_LANG。\n\
ooxp mcp 从标准输入读 JSON-RPC。一行一条，也接受 Content-Length 头。"
)]
struct Cli {
    /// 领域 JSON 路径。`-` 或省略时从 stdin 读。
    #[arg(long)]
    input: Option<String>,
    /// 错误文案语言。请求里的 locale 优先。省略时错误文案是英文。
    #[arg(long)]
    lang: Option<String>,
    /// 把 stdout 的 JSON 缩进打印。
    #[arg(long)]
    pretty: bool,
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().and_then(|arg| arg.to_str()) == Some("mcp") {
        return match mcp::parse_lang(&args) {
            Ok(lang) => mcp::serve(lang),
            Err(message) => {
                eprintln!("{message}");
                ExitCode::from(1)
            }
        };
    }
    let cli = Cli::parse();
    let fallback = Lang::resolve(
        None,
        cli.lang.as_deref(),
        std::env::var("OOXP_LANG").ok().as_deref(),
    );
    match real_main(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err((err, lang)) => {
            let lang = lang.unwrap_or(fallback);
            let payload = err.to_json(lang);
            eprintln!("{}", serde_json::to_string(&payload).unwrap());
            ExitCode::from(err.exit_code() as u8)
        }
    }
}

fn real_main(cli: &Cli) -> Result<(), (Error, Option<Lang>)> {
    let json_text = read_input(cli.input.as_deref()).map_err(|e| (e, None))?;
    let lang = Lang::resolve(
        peek_lang(&json_text),
        cli.lang.as_deref(),
        std::env::var("OOXP_LANG").ok().as_deref(),
    );
    let json_text = inject_locale(&json_text, lang);
    let out = run(&json_text).map_err(|e| (e, Some(lang)))?;
    match out {
        RunOutput::Inspect(tree) | RunOutput::Help(tree) => {
            let text = if cli.pretty {
                serde_json::to_string_pretty(&tree).unwrap()
            } else {
                serde_json::to_string(&tree).unwrap()
            };
            println!("{text}");
        }
        RunOutput::DryRun { ops_applied, parts } => {
            println!("{}", ooxp::dry_run_json(ops_applied, &parts, cli.pretty));
        }
        RunOutput::Written {
            path,
            ops_applied,
            content_type,
            paths,
        } => {
            println!(
                "{}",
                written_json_with_paths(
                    &path,
                    ops_applied,
                    content_type.as_deref(),
                    paths.as_deref(),
                    cli.pretty
                )
            );
        }
    }
    Ok(())
}

fn inject_locale(json_text: &str, lang: Lang) -> String {
    let Ok(mut value) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return json_text.to_string();
    };
    let Some(obj) = value.as_object_mut() else {
        return json_text.to_string();
    };
    if obj.contains_key("locale") {
        return json_text.to_string();
    }
    let tag = match lang {
        Lang::ZhCn => "zh-CN",
        Lang::En => "en",
    };
    obj.insert("locale".to_string(), serde_json::Value::String(tag.into()));
    serde_json::to_string(&value).unwrap_or_else(|_| json_text.to_string())
}

fn read_input(input: Option<&str>) -> Result<String, Error> {
    match input {
        None | Some("-") => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf).map_err(Error::from)?;
            Ok(buf)
        }
        // 带上路径，否则读不到文件时只剩一句 I/O failed，看不出是哪个文件。
        Some(path) => std::fs::read_to_string(path).map_err(|e| io_path(e, PathBuf::from(path))),
    }
}
