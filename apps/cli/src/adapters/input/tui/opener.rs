//! Dispatch a clicked reply link without a command shell.

use std::process::Command;
use url::Url;

// chunk-hzjkm5a6.js, xdr and yJa. A drive letter is not a URI scheme we open.
fn command(target: &str) -> Option<Command> {
    let url = Url::parse(target).ok()?;
    let file = match url.scheme() {
        "file" => {
            let encoded = url.path().to_ascii_lowercase();
            if url.host().is_some() || encoded.contains("%2f") || encoded.contains("%5c") {
                return None;
            }
            let path = url.to_file_path().ok()?;
            let name = path.to_str()?;
            if name.starts_with(r"\\")
                || name.contains(char::is_control)
                || name.contains([',', '=', '"'])
            {
                return None;
            }
            Some(path)
        }
        "https" | "http" | "vscode" | "vscode-insiders" | "cursor" | "windsurf" | "zed"
        | "jetbrains" | "idea" | "slack" | "linear" | "notion" | "figma" => None,
        _ => return None,
    };
    #[cfg(windows)]
    {
        if let Some(path) = file {
            let mut cmd = Command::new("explorer");
            cmd.arg(format!("/select,{}", path.display()));
            return Some(cmd);
        }
        let mut cmd = Command::new("rundll32");
        cmd.args(["url,OpenURL", url.as_str()]);
        Some(cmd)
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new(if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        });
        if let Some(path) = file {
            if cfg!(target_os = "macos") {
                cmd.args(["-R", "--"]);
            }
            cmd.arg(path);
        } else {
            cmd.arg(url.as_str());
        }
        Some(cmd)
    }
}

pub(super) fn open(target: &str) {
    if let Some(mut cmd) = command(target) {
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = cmd.output();
        });
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn reply_links_reveal_local_paths_and_dispatch_allowed_urls_only() {
        for target in [
            "file://remote/share/guide.md",
            "file:///D:/a%2Cb",
            "file:///D:/a=b",
            "file:///D:/a%22b",
            "file:///D:/a%0Ab",
            "file:///D:/a%2fb",
            "file:///D:/a%5cb",
            "javascript:alert(1)",
            "D:/sample/docs/guide.md",
            "docs/guide.md",
        ] {
            assert!(command(target).is_none(), "{target}");
        }
        let reveal = command("file:///D:/sample/my%20guide.md#L12").unwrap();
        assert_eq!(reveal.get_program(), "explorer");
        assert_eq!(
            reveal.get_args().collect::<Vec<_>>(),
            [r"/select,D:\sample\my guide.md"]
        );
        let web = command("https://example.invalid/path").unwrap();
        assert_eq!(web.get_program(), "rundll32");
        assert_eq!(
            web.get_args().collect::<Vec<_>>(),
            ["url,OpenURL", "https://example.invalid/path"]
        );
    }
}
