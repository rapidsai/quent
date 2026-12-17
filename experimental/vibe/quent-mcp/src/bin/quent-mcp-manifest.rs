// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use clap::{ArgGroup, Parser};
use quent_mcp::QuentMcpServer;

/// Generate the Quent MCP tool manifest.
#[derive(Debug, Parser)]
#[command(group(ArgGroup::new("mode").args(["write", "check", "markdown"])))]
struct Args {
    /// Regenerate tool-manifest.json and TOOLS.md.
    #[arg(long)]
    write: bool,
    /// Check that the generated artifacts are up to date.
    #[arg(long)]
    check: bool,
    /// Print Markdown instead of the default JSON.
    #[arg(long)]
    markdown: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let server = QuentMcpServer::new("http://localhost:8080/api")?;
    let json = format!(
        "{}\n",
        serde_json::to_string_pretty(&server.agent_tool_manifest())?
    );
    let markdown = server.agent_tool_manifest_markdown();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let outputs = [
        (root.join("tool-manifest.json"), json.as_str()),
        (root.join("TOOLS.md"), markdown.as_str()),
    ];
    if args.write {
        for (path, content) in outputs {
            std::fs::write(path, content)?;
        }
    } else if args.check {
        for (path, expected) in outputs {
            let actual = std::fs::read_to_string(&path).map_err(|error| {
                format!(
                    "could not read generated artifact {}: {error}; run with --write to regenerate",
                    path.display()
                )
            })?;
            if actual != expected {
                return Err(format!(
                    "generated artifact is stale: {}; run with --write to regenerate",
                    path.display()
                )
                .into());
            }
        }
    } else if args.markdown {
        print!("{markdown}");
    } else {
        print!("{json}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn rejects_unknown_and_conflicting_flags() {
        let unknown = Args::try_parse_from(["quent-mcp-manifest", "--chek"]).unwrap_err();
        assert_eq!(unknown.kind(), ErrorKind::UnknownArgument);
        let conflict =
            Args::try_parse_from(["quent-mcp-manifest", "--check", "--write"]).unwrap_err();
        assert_eq!(conflict.kind(), ErrorKind::ArgumentConflict);
    }
}
